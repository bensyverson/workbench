# Strings trial: dogfood string stage A on two non-founding tasks

The harness for the blind legs of [the strings draft](../../project/2026-12-01-strings-design-draft.md), section 11 (leaf `78nz2P`, harness half): a fresh `claude -p` agent, given only the kit's documents, a task, rules R1 to R8 and a checker, writes a **CPU-tier lambda that reads a string** with stage A's two operations (`s.utf16Codes()`, `fromUtf16Codes(xs, a, b)`). Two tasks, neither a founding example's:

- **P**, a language tool: the parser and evaluator of a small arithmetic-and-`let` language (comments, `^` to the right, syntax errors at a line and column, evaluation errors), source arriving as a string, the syntax tree an **arena** (draft section 9: one growable list of records with a tag and child indices).
- **G**, non-game text layout (Grotesk's word-setting half): break a text on spaces, measure each word from a per-character advance table kept in a **data file**, and place the words on one line.

A leg gets a **scaffold that already runs** (a package folder and `workbench.js`: Dialect with one `tier: "cpu"` slot, Grammar, runtime, UI, a view, and for G the data file); the Definition API is not under test, so its work is done, and only the lambda (and its helpers) in `workbench.js` is the leg's. The size of the workarounds a leg needs is the finding; the integrator writes the findings document.

**No leg has run yet.** This folder is the harness; the integrator runs the legs.

## Run a leg

```sh
scripts/strings-trial/run.sh p /private/tmp/78nz2P-p-sonnet sonnet
STRINGS_BUDGET=8 scripts/strings-trial/run.sh g /private/tmp/78nz2P-g-haiku haiku
STRINGS_SETUP_ONLY=1 scripts/strings-trial/run.sh p /private/tmp/78nz2P-look sonnet   # lays the folder out, starts no agent
```

`<dir>` must be fresh, absolute and outside the repository and `~/.claude`; the sandbox off (`claude` reads `~/.claude`). Dogfood tiers: Sonnet, and at least one Haiku, never Opus; blind legs get the kit's documents. The leg dir is the folder to copy into: `run.sh` makes it. `run.sh` writes `transcript.jsonl`, `stderr.txt`, `log.jsonl` (one line per checker run) and `wall.txt`; `scripts/lens-trial/metrics.js <leg dir>` reads the transcript's metrics. Check a hand-in by hand: `node scripts/strings-trial/check.js <p|g> <leg dir>` (exit 0 clean, 1 violations, 2 bad invocation, 3 the checker failed, 4 the folder is missing); `STRINGS_TRIAL_LOG=<file>` appends one JSON line.

## What is here

| Path | What |
|---|---|
| `LEG-PROMPT.md` | the prompt each leg gets (the text after its `---` line, `<DIR>` filled in) |
| `docs/p/task.md`, `docs/g/task.md`, `docs/rules.md`, `docs/idioms.md` | the tasks, rules R1 to R8 (the draft's section 11 as rules a program decides; R8 is `REPORT.md`'s seven sections) and the idioms page: placeholder snippets only, no worked parser (`prerelease/setup.prerelease.js` holds it) |
| `scaffold/p/`, `scaffold/g/` | the package and `workbench.js` a leg starts from: `exprlang` (slot `run`, Control `source`, outputs `parsed ok value errorLine errorColumn message`) and `wordlay` (slot `layout`, Control `text`, outputs `count total`, state `words`, data file `advances.json`) |
| `setup.js`, `run.sh` | the leg's folder (the kit page lists are `scripts/grotesk-trial/setup.js`'s) and the launcher |
| `check.js`, `checker/` | the command and its parts: `leg.js` (the order of the checks and every code), `scan.js` (the static scan, R1), `play.js` (a session on the page's host: types into the Control, reads outputs and state), `phases-p.js`, `phases-g.js`, `oracle-p.js`, `oracle-g.js` (the checker's own reading of each task in plain JavaScript), `report.js`, `spec.js` |
| `fixtures/p-ref/`, `fixtures/g-ref/` | a reference Program per task (only a `workbench.js`: the tests lay it over the scaffold). **Never given to a leg**; kept outside `test/` so `node --test` does not run them as tests |
| `test/` | `check.test.js` (the reference passes; the R1 scan; the oracles; two behavior refusals), `setup.test.js` (what a leg holds and does not; `check.sh` end to end), `leg-fixture.js` (the scaffold with a reference laid over it and edits applied, rehashed) |
| `prerelease/strings-trial.prerelease.js` | the sweep: one broken variant of a reference for each code. Not in `npm test` (about 4 s) |

## What the checker holds a leg to

It loads `workbench.js` and the package folder through the same code the page uses (`scripts/playground-trial/checker`'s `loadLeg` and the session's env, shared by import), plays the leg on the host's own session, types texts into the task's text Control as the page does and reads the value outputs (and, for G, `run.state(part).words`). Every K, S, H, N, L, U, W and LOAD diagnostic is the kit's.

| Code | Fails when |
|---|---|
| T100 | no package folder or `workbench.js` (`scripts/playground-trial/checker/load.js`'s own code, shared by import) |
| ST110 | a file reaches for the network, a Node built-in, `require` or a dynamic import |
| ST120 (R1) | a file reads text: `.split(`, `.charCodeAt(`, `.match(`, `.indexOf(`, `.replace(`, `RegExp`, a regex literal, `JSON.parse` and the rest of `scan.js`'s list. `slice`, `at`, `includes`, `trim` and the case methods are refused everywhere but a panel (`manifest.modules`), which may cut a list. Comments and string literals are blanked first |
| ST121 (R2) | no slot of the Dialect declares `tier: "cpu"` |
| ST130 | the text Control or a value output is missing or mistyped, or (G) the state has no `words` |
| ST140 to ST143 (P) | a value is wrong; `parsed` or `ok` is wrong; a syntax error is at another line or column (columns count UTF-16 code units); the message is empty, or does not name a stray character or the undefined name or "zero" |
| ST150 to ST152 (P) | a deep input that must be answered (100 nested parentheses, 100 unary minuses, a 2,001-character sum) is not; much deeper nesting (1,900 levels) is neither answered correctly, nor an error with a message, nor stopped by the kit |
| ST151 | the part stops on an ordinary input, or on its first run, or on a deep one with a code other than N015 |
| ST160 (R3, P) | the Program pushes no record onto a list, or pushes a list onto a list, or makes a `Map` (a scan of the text: the lowered type is not read) |
| ST170, ST171 (G) | the words (text, start, count) are wrong; a width, an `x` or the total is wrong |
| ST172 (R7, G) | no JSON data file of the table's shape; or, with every advance in the data file changed (a copy of the leg, rehashed), a width does not follow |
| ST180 | `REPORT.md` is missing, lacks a section or has them out of order, or a section has under 3 words |

**N015 is a finding, not a failure.** A kit trap on a deep input (P) or a very long text (G) prints as `note: design finding: …` and does not fail the leg (draft section 11, R5); on an ordinary input it is ST151. The oracles are in plain JavaScript; the task pages state the same language in words. The P reference passes 142 sources (45 ordinary, the rest seeded generated programs and their one-character mutations); G checks 17 ordinary texts, 50 seeded ones and 4 long ones, twice.

## Not checked, and why

- **The interpreter result equals the emitted-JS result and the step count (draft R5's differential).** The host plays a leg on one engine; the differential belongs to the kit's own lowering tests. A leg's lambda gets the kit's, not a second engine's, check here.
- **R3 beyond the scan** (a recursive or nested-list node type) and **R4** (a map): the kit refuses a `Map` and a list pushed onto an empty list on its own (L003, L012); the scan only catches the plain forms.
- **A grammar-driven parser** (the rung 3 playground's PEG with the grammar as a second Control, R6's rule rename): the brief for this trial fixed the language. P's R6 is the language's own evaluation error. A grammar-as-data arm is a later leg.
- **Kerning, line breaking at a width** (the draft's G row): G is words and advances only.

## What the build found about the kit

Each is from this build, 2026-12-01, by the command shown.

- **Fixed 2026-12-01: a `while` in a helper whose body calls a looping helper did not build** (`L015 expr got 3 arguments`, `expr takes 0`, and the L014, S101 and L007 that followed, all at the `.run(` line). Cause: a helper that fails the subset check (a `while` before a CPU slot is known to reach it) returned no arity, so its signature said "takes 0"; the caller then failed L015 under the CPU rules, its call was dropped, and nothing was left to correct the arity. Recursion and the names `expr` and `at` were not involved. Regression: `kit/lower/test/helper-arity.test.js`.
- **Diagnostics in a helper are all reported at the `.run(` / opening line**, not the helper's: with a dozen helpers, an L-code names no line to fix. Not fixed: the line inside the helper's own text is on the diagnostic (`lambda.loc`), but the helper's line in the file is not known to the build (top-level helpers arrive as `String(fn)` and the scan's `sources` carry no position), so it needs a position in `BuildOptions.sources` and a printer that uses it.
- **`let <t> = <xs>[<i>]` that a loop reassigns is possibly empty (L008) in the loop's test even after `<t> != null &&`;** a helper that returns the number a test needs (the reference's `kindAt`) avoids it. `??` in a `while` test is L012; a helper called in the test is fine. By design: only a `const` is narrowed (`nullFacts`, kit/lower/nullcheck.js); a `let` would need flow analysis across the reassignment.
- **Fixed 2026-12-01 for a list: `names = [""]` then `names.push(<str>)` was L003.** A `let s = ""` was already `str` (kit/lower/stmt.js widens a `let` of a string literal), so `s = "undefined name " + n` builds; a list literal the lambda changes is now a growable list of `str` the same way.
- **A list literal handed to a helper that pushes onto it is `L020`** unless the lambda changes the list itself; the lambda that builds it with `[]` and `push` is fine. A scalar read from such a list needs `?? 0` (a bounded literal does not accept it: L003), so a shared `at(<xs>, <i>)` helper is the practical form.
- **A deeply recursive descent is bounded by the call budget (372):** the reference's three calls per parenthesis level reach 100 levels; a power chain of 1,900 terms (`2^1^1…`) traps `N015` ("calls nested past the depth budget"), which the checker notes. Evaluating the arena by a loop over indices (children are pushed before parents) never recurses.
- **The scaffold's whole package plays on the first try** (`wb run` of `scaffold/p/workbench.js`: a Control, a runtime calling `kernels.run(src)`, a struct result with a `str`, a `list(struct, 2048)` result with `str` fields, a `json` data file passed as a `list(f64, 128)` argument): stage A works end to end in a runtime's `init` and `step`.
- **Checker speed:** a full P check (142 sources) takes about 0.6 s, a full G check (two tables) about 0.3 s.

## Traps

- **`node --test` runs a JavaScript file under `test/` as a test** → the reference Programs sit in `fixtures/`, beside `test/`, not under it: they import `kit/workbench`, which only the kit's loader resolves. (confirmed 2026-12-01)
- **`npm run typecheck` reports errors in a scaffold or a reference** → each file starts `// @ts-nocheck` (its imports are `kit/define` and `kit/workbench`); keep the line when editing. (confirmed 2026-12-01)
- **A scaffold's package fails to load with a K code after an edit** → rehash it: `node scripts/pkg/hash.js scripts/strings-trial/scaffold/<p|g>/<package>`; `test/leg-fixture.js` rehashes each copy it edits. (confirmed 2026-12-01)
- **A new reference edit's `from` text is not found** → the edit tests copy `fixtures/<task>-ref/workbench.js` as it stands: change the reference and its edits together, then run `prerelease/strings-trial.prerelease.js`. (confirmed 2026-12-01)
