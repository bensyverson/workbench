# Playground trial: a language playground on today's kit

The harness for rung 3 of [the pressure ladder](../../project/2026-12-01-post-slice-pressure-ladder.md) (leaf `DxUdMy`). A blind `claude -p` agent, given only the kit's documents, a task, rules and a checker, builds the first slice of [Ben's Language Design Playground](../../project/2026-11-27-workbench-sketches.md): a tiny expression language (a calculator with variables and functions) whose source is a **text Control**, whose parser is made at run time from a **grammar that is a second text Control** (so editing a rule changes what parses), with parse errors at a line and column, the tree in a view and the result in a view. The leg must also report where Bench (the Runtime Subset: no string indexing, no growing lists) stopped it and what it did instead; the task says that account is graded.

**No leg has run yet.** This is the harness; the main thread runs the legs (Sonnet, and at least one Haiku, never Opus: the dogfood tiers) and writes the findings. Per the local ruling, a non-game leg: this one is.

## Run one leg

```
scripts/playground-trial/run.sh /private/tmp/DxUdMy-<model> <model>
```

The directory must be fresh, absolute, and outside the repository and `~/.claude`. `PLAYGROUND_BUDGET` caps the spend in dollars (default 15); `PLAYGROUND_SETUP_ONLY=1` sets the folder up and stops. The leg gets `task.md`, `rules.md`, the kit's author documents under `docs/` as laid out in the repository, `check.sh` and `hash.sh`; `check.sh` logs each run to `log.jsonl`, and the brief is `brief.md`'s text after its `---` line. Check a folder by hand with `node scripts/playground-trial/check.js <dir>` (`PLAYGROUND_TRIAL_LOG` appends one JSON line per run).

## What is here

| Path | What |
|---|---|
| `docs/task.md`, `docs/rules.md` | the task (Ben's sketch quoted word for word; the grammar notation; the calculator language; the names the checker reads; the Bench account; the kit gaps) and the rules (R8 is REPORT.md's eleven sections). Placeholders only, no code block: `prerelease/setup.prerelease.js` holds it |
| `brief.md`, `run.sh` | the brief and the launcher |
| `check.js`, `checker/` | the command (exit 0 clean, 1 violations, 2 usage, 3 the checker failed, 4 the folder is missing) and its parts: `leg.js` (the order of the checks), `load.js` (loading a leg as the page does; a play session on it), `phases.js` (the table, the grammars, the views, the capacity gap), `views.js` (what the views show, as text), `report.js` (REPORT.md), `pathological.js` (the child process), `spec.js` (all the data), `env.js` (the page's session in Node) |
| `fixtures/reference-leg/`, `fixtures/reference-leg-notes.md` | a small leg that passes the checker: a package `calc` (a PEG interpreter in trusted runtime JS, an evaluator, two panels, two text Controls) and `workbench.js`; the notes are its `REPORT.md`, kept under another name and copied in by the tests. **Never given to a leg** |
| `test/` | `check.test.js` (the reference passes; each broken variant fails with its code), `setup.test.js` (what a leg holds and does not; the task says what the checker reads), `leg-fixture.js` (a copy of the reference with edits, rehashed) |

## What the checker holds a leg to

It plays the leg's workbench on kit/page/host's own session (the page's), sends text through the `source` and `grammar` Controls as the page does (`session.control`), and reads the leg's value outputs `parsed`, `ok`, `value`, `errorLine`, `errorColumn` and `grammarOk` and the text of its render and panel views. Every K, S, H, N, U, W and LOAD diagnostic is the kit's.

| Code | Fails when |
|---|---|
| T100, T101 | no package folder or no `workbench.js`; the workbench did not build |
| T110 | a file reaches for the network, a Node built-in, `require` or a dynamic import (read from the text, so it holds when the kit loads the file) |
| T120, T121 | no text Control `source` or `grammar`; a value output missing or of another type |
| T122, T130 | a Control declares no starting `value`, or sending it changes what the run shows; the starting source and grammar do not parse and evaluate |
| T140, T141, T142 | a source's value is wrong; `parsed` or `ok` is wrong; an error is at another line or column than the farthest failure |
| T150, T151 | editing the grammar Control does not change what parses; a grammar in the task's notation is refused or not taken |
| T152 | a grammar that is not one (a rule that names nothing, an unclosed literal, no rule at all) stops the part, is taken as good, or leaves the parser unrecovered; the same for a left-recursive one |
| T160 to T163 | no view shows the source's numbers and names; the views do not change with the source; no view shows the result; no view shows a parse error's line and column |
| T170, T171, T172 | a pathological input is not answered inside the budget (the checker kills the child), takes over it, or stops the part or gives a wrong answer |
| T180, T181 | REPORT.md is missing, lacks a section or has them out of order; its Bench account is under 40 words with no kit code and no "did not try", or its "what I did instead" is under 25 words or does not say where the parser runs |
| T190 | a **kit gap** is unmet and REPORT.md's Kit gaps does not name its id |

**Kit gaps** (`spec.js` `GAPS`): a requirement the kit may not let a leg meet. `GAP-capacity`: the boxes take 2,000 and 4,000 characters and a source of that length parses in 3 s. `GAP-source-view`: a render view of the leg's own holds a native text input bound to the `source` Control (so the error can be marked in the text typed). Met, they are a note (`kit gap met`); unmet and named in the report, a note (`kit gap (reported)`); unmet and not named, T190. The harness author could not say, from the documents, whether either is a gap; see "What the build found".

The pathological inputs (`spec.js` `PATHOLOGICAL`): 100 nested parentheses, a 2,001-character sum, 60 `a` against a grammar that reads each `a` three ways (exponential without a memo), and 500 open brackets. Each runs in a child process (`checker/pathological.js`) under a budget of 3 s (`PLAYGROUND_PATHOLOGICAL_MS`, or `options.budgetMs`), killed when a case outlasts it.

## What the build found about the kit

Each is from this build, by the command shown (2026-12-01).

- **A text Control and a parser in trusted runtime JS work end to end.** A package's runtime reads a text Control's records as `inputs.<input>` (an Event input `Event<{ value: str }>`), parses in plain JS and keeps the result as state; panels and value outputs read it. The reference leg runs under `node scripts/wb/wb.js check scripts/playground-trial/fixtures/reference-leg/workbench.js` and `... run ... --state`. No Bench is involved: the Program is only a name. The text Control declares `max` with no cap (4,000 and 6,000 here are accepted; `kit/define/ui/controls.js` checks only "a whole number of at least 1").
- **Bench's refusals today** (probe of five one-line lambdas in a throwaway package, `node scripts/wb/wb.js check`): `s.length` is L002; `s[0]` is L009; `const out = []` then `push` in a Bench slot is **L012** (the feasibility findings say L003, which is the old code); a `while` is S101; a helper that calls itself is L007.
- **CPU tier stage 1 runs end to end for what a parser's scanner needs.** A slot with `tier: "cpu"` whose lambda reads `list<f64>` of character codes, loops with nested `while`, grows a list with `push` and returns it, built, played (`wb run --state`) and was called from a runtime's `init` as `ctx.kernels.<slot>(<codes>)`; the result was right. Met on the way: `codes[i]` needs `?? 0` (L003 otherwise); a `while` test cannot contain `??` (L012: keep a flag); strings are not in the tier, so the runtime must turn text into codes first; a handed list is read-only. **Not built:** a PEG interpreter in the tier, which would need the grammar as numbers and the interpreter as Library entries or a lambda in the Program's text. The harness does not ask for it, and the task asks a leg to try and say.
- **Run-to-run nondeterminism from JS stack depth (N003).** A recursive parser that reaches near the stack limit (200 nested parentheses through six rules) failed the kit's "each step runs twice and must agree" check about one run in eight under load, because the overflow point moves. The reference bounds its rule depth (1,000); a leg that does not may meet N003 on a deep input. The checker's deep case is 100 for that reason.
- **The editor offers a package nothing.** `kit/page/host/editor-panel.js` is the generated `editor` view: the Program's text in a textarea over a `<pre>` mirror, Apply, Undo, Redo and one marked line (`reveal`). A package cannot supply highlighting or markers to it, and its text is the Program's, not a text of the package's. The playground's two texts are therefore Controls (the generated form is a plain text box) or a view's own bound input (`GAP-source-view`).

## Traps

- **A leg's check is T172 with `N003` in its message, on some runs only** → the parser overflows the JS stack at a depth that varies from run to run; bound the rule depth well below the stack, as `fixtures/reference-leg/calc/peg.js` does. (confirmed 2026-12-01)
- **`npm run typecheck` reports errors in `fixtures/reference-leg`** → each fixture file starts `// @ts-nocheck` (its imports are `kit/define` and `kit/workbench`, which tsc cannot resolve); keep it, or add the folder to `tsconfig.json`'s `exclude`. (confirmed 2026-12-01)
- **A new file in a fixture or a variant fails the kit's load (K codes)** → rehash it: `node scripts/pkg/hash.js scripts/playground-trial/fixtures/reference-leg/calc`; `test/leg-fixture.js` rehashes each copy it edits. (confirmed 2026-12-01)
- **The reference leg has no `REPORT.md` of its own** → its report is `fixtures/reference-leg-notes.md`, copied in as `REPORT.md` by `test/leg-fixture.js` (a subagent's Write tool refused the name, 2026-12-01); a check of `fixtures/reference-leg` directly gets T180. (confirmed 2026-12-01)
