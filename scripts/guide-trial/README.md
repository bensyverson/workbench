# guide-trial

The cross-model blind trial of the agent-facing guide ([the bootstrap design](../../project/2026-12-08-wb-bootstrap-design.md), "What this asks of `workbench`" item 6): a model is told only "Make a <thing> using bensyverson/wb" and given the assembled `wb` tree (`SKILL.md`, `guide/`, `reference/`; [release-wb](../release-wb/README.md) makes it) in place of a fetch. It builds a page and writes a report on what it read and guessed. The trial tests the guide, not the model: a leg's difficulty is feedback on the guide ([dogfooding](../../project/dogfooding.md)).

Two arms run the same tasks and models: **arm A** (the default) gives the leg the help up front, as above; **arm B** has it dream the language first, as JavaScript in `dream/` with no docs read, and only then read `SKILL.md` and migrate the design to Bench (the question: does dream code first beat help up front; the verdict decides whether `guide/start.md` teaches examples first; leaf NN5lWK in `job`). A blind judge scores the language each leg delivered.

Three tasks, each a plain request with no syntax and no hint, chosen so no founding example is the floor: `drums` (music; a pad held and a step sequencer), `epidemic` (data; sliders and plots), `pendulum` (physics; a drag, the frame clock, a trail).

## Files

| Path | What |
|---|---|
| `tasks/<task>.md` | the request (line one) and at most three sentences of what the person wants to do |
| `LEG-NOTE.md` | arm A's one fixed paragraph after the request: the repo is at `./wb`, work in this folder, deliver `page.html`, write `REPORT.md` with the five sections |
| `LEG-NOTE-b.md` | arm B's paragraph (stands alone: keep its shared sentences in step with `LEG-NOTE.md`): before opening `./wb` write `dream/`, a fluent JavaScript builder for the domain with composable parts, lambdas where a part needs behavior of its own and three example Programs from simple to complex; then read `SKILL.md`, migrate to Bench, build the page, and add a sixth `REPORT.md` section, "What the migration changed" |
| `setup.sh <task> <model>` | makes the leg folder outside the repo (`$HOME/wb-trials/<date>-<arm>/<task>-<model>/`) and its run folder beside it, which holds `arm.txt` and, for `haiku` and `sonnet`, `settings.json` (the sandbox below): `wb/` (assembled) and `bin/` (`wb`, a wrapper; `wb.bin`, a copy of the main checkout's release binary; `core.wasm`, a copy of its core, which the wrapper passes to `bundle` as `--wasm`), so nothing the leg can read names the main checkout; for `deepseek` also `opencode.json`. **One binary, core and guide per trial dir:** the first leg set up in a trial dir assembles the guide and copies the release `wb` and core into `<trial dir>/.pinned/` (a dot folder, so `tally.sh` and `judge.sh` skip it); every later leg copies from there, even when a newer build or guide exists by then, and each run folder's `pinned.txt` records the sha256 of `wb.bin` and `core.wasm`, `wb --version`, the guide's `VERSION` (`0.1.0+<git commit>`) and the pin time. Delete `.pinned` to re-pin |
| `run.sh <task> <model>` | runs the harness in the leg folder with `PATH=<leg>/bin:$PATH`; saves `prompt.txt` (the task plus the arm's LEG-NOTE), `transcript.jsonl`, `stderr.txt`, `wall.txt`, `exit.txt`, `model.txt` in the run folder `<leg>.run/`, beside the leg, never in it |
| `check.sh <leg>` | the mechanical checks; writes `check.txt` in the run folder. `check.sh --recheck <leg> [<leg> ...]` reruns it on legs already checked (a leg with no `check.txt` is refused), printing the old and new `RESULT` line; it rewrites only `check.txt`, `recovered/`, `shot.png` and `page-made.html`, never a report, judge or transcript |
| `judge.sh <trial dir> [...]` | the blind judge: one Sonnet `claude -p` per leg, with no tools, told neither arm, model nor leg, over the leg's delivered `.bench` files (outside `wb/` and `bin/`, packages included) and the task's request, legs shuffled across the trial dirs given; scores `READS`, `WORDS`, `LEARN` 1 to 5 with a one-line reason each into `<leg>.run/judge.txt` (rubric in the script: fixed, so scores compare only within one rubric) |
| `tally.sh <trial dir> [...]` | one row per leg: run (the trial dir's name), arm (`-` for a run that predates `arm.txt`), model, task, checks, wall seconds, difficulty, guess lines, the judge's three scores, report size, then the measured metrics (below, ending with arm B's dream seconds); give both arms' dirs for one table |
| `metrics.js <transcript.jsonl> [--json]` | the metrics of one leg, parsed from its `transcript.jsonl` (Claude stream-json, OpenCode json, pi json); `tally.sh` calls it; `--json` gives the parts apart (fresh input, cache read, cache write, `wbNotRun`, `dreamSeconds`) |
| `recover.js <page.html> <dir>` | writes the Bench sources a bundled page embeds (`<script id="wb-docs">`); `lib.sh`'s `recover_sources` wraps it for `check.sh` and `judge.sh` |
| `test/` | `node:test` over the scripts with a fake `claude` (arm switch, sandbox settings, arm B's prompt, judge, tally, source recovery) and over `metrics.js` and `recover.js` with small fixture transcripts |
| `with-timeout.pl` | the per-leg timeout (macOS has no `timeout`): kills the harness's process group |
| `opencode.json` | the permission block `setup.sh deepseek` copies into the leg folder |
| `lib.sh` | shared paths and the task and model checks |

Environment: `ARM` (`a` default, or `b`; setup, run and judge need the same value, and `run.sh` refuses a mismatch with the leg's `arm.txt`), `LEG_PROMPT_FILE` (`run.sh` only: replace the prompt, for a smoke run of the harness settings), `JUDGE_MODEL`, `JUDGE_MAX_BYTES`, `WB_TRIAL_DIR` (the run's folder), `WB_TRIAL_DATE`, `LEG_DIR` (one leg's folder), `GUIDE_DIR` (another guide than `guide/`, read by `assemble.sh`), `WB_MAIN` (the main checkout, found from `git` otherwise), `LEG_TIMEOUT` (seconds, default 2700).

## Dispatch

1. In the main checkout: `cargo build --release -p wb-cli` and `cargo build --release --target wasm32-unknown-unknown -p wb-wasm`.
2. For each arm (`ARM=a` or `ARM=b`, same value on every call), each `<task>` and `<model>`: `scripts/guide-trial/setup.sh <task> <model>`, then `scripts/guide-trial/run.sh <task> <model>` (sandbox off; each leg is minutes to 45 minutes, so run legs in the background, a few at a time). Models:

| Model | Command `run.sh` builds |
|---|---|
| `haiku`, `sonnet` | `claude -p --model <m> --output-format stream-json --verbose --permission-mode dontAsk --settings <run>/settings.json --add-dir <leg> --setting-sources project --strict-mcp-config --disable-slash-commands --disallowedTools WebFetch WebSearch`. No command allowlist: `setup.sh` writes the run folder's `settings.json` to turn on Claude Code's OS sandbox (`sandbox.enabled`, `autoAllowBashIfSandboxed`, `allowUnsandboxedCommands: false`) so any shell line (`a && b`, `for`, `;`, redirects) runs, confined by the OS: writes only in the leg folder, `network.allowedDomains: []` (no network), reads denied under `$HOME` and the main checkout except the leg folder (`filesystem.denyRead` / `allowRead`); permissions allow `Bash` and the file tools `Read`, `Write`, `Edit`, `Glob`, `Grep` for the leg folder's paths only, and deny `WebFetch`, `WebSearch` and `Read` of the main checkout. Proved 2026-12-08 on a Haiku smoke leg set up by `setup.sh` and run by `run.sh` with `LEG_PROMPT_FILE` (leg under `$HOME`; 12 calls, 11 s, one prompt): `ls && echo ok > out.txt` and `for i in 1 2 3; do echo $i; done` ran, `wb --help` ran, the Write tool wrote `out2.txt` in the leg folder; `curl https://example.com` failed (`CONNECT tunnel failed, response 403`, `deny network-outbound`); `echo x > ~/...` and the Write tool outside the leg were refused; `cat ~/git/workbench/AGENTS.md`, `cat ~/.zshrc` and `ls ~/wb-trials` failed (`Operation not permitted`), the Read tool on the main checkout was denied, and WebFetch was not available. A first try with `dontAsk` and no `Bash` allow rule still refused the `for` loop: the bare `Bash` allow rule lets any line run, the sandbox contains it |
| `deepseek` | `opencode run -m opencode-go/deepseek-v4.1-flash --auto --format json`, with `opencode.json` in the leg folder (`opencode.json` here: bash denied but the same list, edits allowed, no web, no path outside the folder; proved 2026-12-08: `curl` and a read of `/etc/hosts` refused). An env `OPENCODE_CONFIG_CONTENT` block did not override the global config, so it is a project file |
| `qwen` | `pi -p --provider splash --model qwen4-35b-a3b --mode json --no-context-files` (needs the local server at `http://127.0.0.1:8080`; `run.sh` stops with exit 3 when it does not answer). **pi has no permission system or working-directory restriction: this leg runs with full shell access, in the leg folder as its cwd only by convention. The main thread asks Ben before running it.** |

Opus never (`run.sh` refuses it).
3. `scripts/guide-trial/check.sh <leg folder>` for each, then `scripts/guide-trial/judge.sh <trial dir> [<trial dir>]` (both arms' dirs together, so the order is shuffled across arms; run it after the legs finish), then `scripts/guide-trial/tally.sh <trial dir> [<trial dir>]`.
4. Read every REPORT.md and every `shot.png` by hand. The tally is an index to them.

## What check.sh checks

Every `.bench` outside a `packages/` folder passes `wb bench check` (and `wb check` when it holds a `workbench` block); `page.html` exists (else `wb bundle` makes one from `main.bench` or the first file, and the step fails); the page loads in headless WebKit (`sleepy`) after four seconds with no console `error` or `warn` line (the page prints each finding there) and no `.wb-diag` row but notes (a layout finding is a note, information only: Ben, 2026-12-08); `shot.png` is written. `RESULT: n/m steps passed`.

**A leg that delivered only `page.html`** (it worked in `$TMPDIR`, so no `.bench` is in the leg folder; two Haiku legs did): `check.sh` and `judge.sh` recover the Bench sources the bundled page embeds (`wb-docs`, a JSON list of `{name, text, package?}` that `crates/wb-bundle` writes; a Program file lands at its name, a package's files under `packages/<package>/`) into `<leg>.run/recovered/`, never into the leg folder, and check or judge those. The check log names them `recovered/<file>`. Recovery happens only when the leg folder holds no `.bench` of its own; a page with no `wb-docs` (not a bundle) recovers nothing and the step still fails with "no .bench file written". The recovered text is what the page was built from last, which may differ from a scratch file the leg abandoned.

**What it cannot say.** Whether the page does what the task asked, whether it is any good to look at or hear, whether a drag or a held pad works (it plays nothing), and whether the leg followed the guide or got there another way. A pass is a floor. Judge by `shot.png`, the page opened by hand, and the report.

## What tally measures

The last seven columns come from `<leg>.run/transcript.jsonl` (`metrics.js`; Ben, 2026-12-08: the numbers to drive down, besides wall time). They are measured, unlike `guesses`, which a model reports about itself. `-` means no transcript; a leg still running (no `exit.txt`) shows what its transcript holds so far.

| Column | Measures | Limits |
|---|---|---|
| `in` | input tokens summed over every turn: fresh input + cache reads + cache writes | repeats the whole context each turn, so a long leg grows roughly with the square of its length; it is the help consumed, not the help's size. Compare it with `ctx` |
| `ctx` | the last turn's input size (fresh + cache read + cache write): what the model held at its last call | one turn, not a peak, though context only grows. A leg cut off by a timeout shows its last finished turn |
| `out` | output tokens including thinking, summed | OpenCode reports reasoning apart from output and `metrics.js` adds it; Claude's `result` total and pi's `output` already include it. A trailing `+` marks a lower bound: a Claude leg with no `result` event (still running), whose per-message counts in the stream are early snapshots |
| `wb-err` | shell calls running `wb` whose command line exited nonzero | see below |
| `wb-ok` | shell calls running `wb` that exited 0 | see below |
| `err%` | `wb-err` / (`wb-err` + `wb-ok`) | `-` with no `wb` call |
| `dream` | arm B only: seconds from the transcript's first timestamp to the first tool call that reads `wb/SKILL.md`, `wb/guide/` or `wb/reference/` (a command or path, not text a leg writes into a file), so `wall` minus `dream` is the migration and build | `-` when no such call (a leg that never read `wb/`, or arm A). A call is stamped when the harness records it, pi's at the end of the turn that issued it, so a few seconds of difference between harnesses; `ls wb/` is not a read; a leg that peeked early has a short dream (see the arm B note below) |

Cached input is counted as input in all three harnesses, so a cache hit does not make a token disappear; the parts (fresh, read, write) are in `metrics.js --json`. pi's local server reports `cacheRead` too, but no cost; a number from one harness is comparable with another's only roughly (different tokenizers, different system prompts, different tool lists).

**What counts as a `wb` call.** A shell tool call (Claude `Bash`, OpenCode `shell`, pi `bash`) whose command line runs `wb` in command position: bare, by path (`./bin/wb`, `/…/bin/wb`), after `cd … &&`, `;`, `|`, `$(`, `do`, `then`, or an env prefix. `ls wb/`, `cat wb/SKILL.md`, `cd wb`, and `wb` inside quotes, a comment or a heredoc body are not calls (so `bash -c 'wb …'` is missed). Each command line counts once, with one status, however many `wb` runs it holds.

- **A compound line** (`wb a && wb b`, a `for` loop, `wb a; wb b`) has the shell's status, the last command's (or the first failure's, with `&&`): one nonzero run inside a `;` list that ends well counts as ok.
- **A pipe** (`wb … | head`) has the last stage's status, so a failing `wb` there counts as ok. (No `pipefail` is set.)
- **`; echo "exit $?"`**: a line that echoes its own status makes the shell tool exit 0. When the command contains `$?` and the output ends a line with `exit N`, `rc N` or `status N`, the largest N is the status (inferred from text, so a wrong guess is possible). Haiku legs do this often.
- **What each harness reports.** Claude gives no exit field: a failing Bash call is a result with `is_error` and the text `Exit code N`; a call with no such text and no `is_error` is ok. OpenCode gives `metadata.exit`; with none, a completed call counts as ok. pi gives `exit_code`; with none, its `isError` decides.
- **Calls that never ran `wb`** (the harness refused the command: Claude `is_error` without an exit code, OpenCode status `error` such as `Permission denied`) are in neither column (`wbNotRun` in `--json`). A call launched in the background (Claude `run_in_background`) has no status and is skipped. A call with no result yet (a leg still running) is not counted.
- **Timeouts and killed commands** count as errors where the harness marks them errors (pi), and are not seen otherwise.

## What could tilt it

- **The stub or the real guide.** A leg is only as good as the guide it was given; record `wb/VERSION` (the commit it was assembled at) with each run.
- **Haiku and Sonnet run in the user's Claude Code**, with user settings off but, possibly, a user `CLAUDE.md` still read; DeepSeek and Qwen run in other harnesses with their own system prompts. A model difference is partly a harness difference.
- **The leg can see the machine, less than before.** The sandbox stops a Bash line reading anything under `$HOME` but the leg folder, so `~/git/workbench` and the other legs are out of reach; it can still read system paths (`/etc`, `/opt`, `/tmp`), and a trial dir outside `$HOME` gets only the leg's own `allowRead` and the main checkout's deny, not the `$HOME` one. DeepSeek's `external_directory` denial is similar; the Qwen leg has no limit. Check each transcript for paths outside the folder.
- **`GUESS:` counts are lines, not decisions.** A model that writes long guesses on one line scores low; compare the REPORTs, not the column.
- **A leg's difficulty score is its own.** Models rate themselves differently; compare within a model across tasks first.
- **The wrapper's `--wasm`** makes `bundle` work where a release's `wb` would embed the core; the real binary will not need it.
- **Arm B's "before ./wb" is a request, not a lock.** The leg folder holds `wb/` readable, so a leg can look first; read each B transcript for the first read of a `wb/` file against the writing of `dream/`. A weak leg may skip `dream/` or write JavaScript that does not run (the note says not to mind).
- **The judge sees only `.bench` text.** A leg that delivered no `.bench` scores `-`; a Program is judged without its package unless the package's `.bench` was delivered. One Sonnet call per leg is a noisy reading: compare means over legs, and rerun a leg by deleting its `judge.txt`. It reads each whole file, machinery included, so a one-file leg is marked down for the plumbing beside its Program (pendulum-haiku B: READS 2); a Program-only judge was weighed and not built, because it changes the rubric and no tool finds the Program text in a one-file leg reliably (see the findings, Harness). The rubric in `judge.sh` is fixed: change it and scores no longer compare.
- **Tasks one sentence apart are not the same size.** `drums` needs sound and a hold; the `pendulum` a drag and a frame clock. Do not rank tasks by score.

## Traps

- **A leg opens its page on the person's screen** → the guide's shell page says to open the page when done; the Claude legs' settings deny `open` and `xdg-open` (added mid-run 2026-12-08); a Qwen leg (pi, no permissions) still can. (confirmed 2026-12-08)
- **A `for` loop is refused under `--permission-mode dontAsk` although the sandbox is on** → the settings need the bare `Bash` allow rule beside `sandbox.autoAllowBashIfSandboxed`; the sandbox, not a rule list, contains it. (confirmed 2026-12-08)
- **A rule `Read(/Users/x/**)` does not match; `Read(//Users/x/**)` does** → permission rules take `//` for an absolute path; `setup.sh` writes that form. (confirmed 2026-12-08)
- **The leg folder gains a `.claude/` folder** → Claude Code makes it from the project settings source; `check.sh` and `judge.sh` read only `.bench` files. (confirmed 2026-12-08)
- **`sleepy` reports a `page.bench` E005 on a good page** → seen on a bundle of `examples/lens-bench/lens-bench.bench` queried with `sleepy query --selector .wb-diag --wait-for .wb-app` right after load: `page.bench 1:1 E005`, a `bench 1` first-line finding on a file the page does not hold; gone when queried with `--wait-for js:performance.now()>5000` (cause not found; a page bug candidate); `check.sh` waits four seconds before it looks. A slow machine may need longer (edit `performance.now()>4000`). (confirmed 2026-12-08)
