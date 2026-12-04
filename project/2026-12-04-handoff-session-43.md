# Handoff: session 43 (2026-12-04)

Start with `job orient`, then this doc. It is current only if nothing has been committed after the commit that adds it. Ben asked for **Sonnet implementers and reviewers**; blind legs stay Sonnet plus Haiku.

## Next

1. **`0bsBsX`: a third probe of the Bench modules design**, with a language whose lambdas' types depend on the Program: the data workbench (columns a Program declares, read by lambdas) or the sequencer. Neither round so far tested this (design 2.8 rule 6), nor key paths (2.7). Use [modules3](../scripts/bench-lang-trial/drafts/modules3/modules.md), fresh Sonnet and Haiku legs, a one-page task in the style of `task-fm-module.md`, and `check-modules.sh`. It may need the generics ruling's first use (`Column<T>`). Then close `0bsBsX`, or turn its stages (design section 6) into a plan.
2. **`t00CMi`: round 6 of the core draft**, adopting [round 5's table](2026-12-04-bench-language-trial-round5-findings.md): `inout` changes survive a failing callee; recursive unions; string `<` by code point; hex and `\r` literals; widening integer conversions; list `startsWith(at:)`, `lastIndexOf` and `truncate`; `m[k, default:]` as a place; `{n:,}`. Then a numeric or view-computation task (Lens Bench or the scene).
3. Both feed one reference, so if one session does both, gang them into one combined blind run (batch-dogfood-legs).

## What landed (all on `main`)

- **[The native definitions design](2026-12-04-bench-native-definitions-design.md)** (`89999245`) turns the sketch into rules and maps every `defineDialect`, `defineGrammar` and `defineRuntime` key onto them. The rules:
  - a builder is a record whose fields are chain steps;
  - a map keyed by a name kind declares names;
  - checks return every problem, and `describe` gives the text;
  - the step's parameters are the ports;
  - `file` constants and `Param` ids replace `ctx.files` and `$`;
  - one binding-time rule.

  It also writes the retirement criterion for the JavaScript path. Its revision blocks at the top carry what the probe changed.
- **The modules probe, two rounds** ([round 1](2026-12-04-bench-modules-probe-round1-findings.md), [round 2](2026-12-04-bench-modules-probe-round2-findings.md)). The tasks were the FM synth with a lambda and params added, and langplay as the non-game leg.
  - Guesses fell from 13 to 3 (FM Sonnet) and from 13 to 8 (FM Haiku).
  - No string stands for a name in any round 2 file, and the FM state holds only what running changes.
  - The builder, names, labeled arguments, the `language` block and ports converged. What is left is notation and edges.
- **[Round 5 of the core draft](../scripts/bench-lang-trial/drafts/round5/bench.md) and task 4, the PEG runner** ([findings](2026-12-04-bench-language-trial-round5-findings.md)). In both ports, `fails <E>` where the caller branches reads clearly, and the hand-checked spots are right. `m6U61N` is closed.
- **Demand-only presets play as clock none** (`b033ed5e`, `2wfgZM` closed): an example run alone has no scrubber when every part steps on demand. A Sonnet agent built it, and I read the squashed diff in full. The decision lives in `kit/workbench/check.js` (`demandOnly` in `whole.js`), where `composed.clock` is made, not in the page, as the brief had said. The agent was right to put it there.

## Reviews

- **`b033ed5e`** was reviewed by the integrator's full read of its squashed diff (98 lines). Under review-major-changes-only it is small and fail-safe: it only hides a meaningless scrubber.
- **Everything else** is design documents and trial material, which the review triggers don't cover.

## Tests

- The fast suite ran in every commit's hook and passed: 6,329 tests after `b033ed5e`.
- `npm run test:prerelease` at wrap-up: 68 tests, 68 pass, 0 fail (72 s). Session 42's run never happened: the `job label` command before it in the same chain failed.

## Open

- From session 42, unchanged: `7D8NGV`, `liDGLz`, `px0Cfx`, `9fvyzh`, `iv5Apm` items 3 to 7, `RRM33h`, `vYDMiX`, `45JHYc`, `GRb4XQ`, `MtAuiy`, `0U1UjY` (behind the language), and the stale worktrees (15 listed by `git worktree list`; none from this session).
- The artifacts were not republished. No published artifact changed: the clock fix affects presets, so republish the gallery when it is next touched.

## Decisions made without Ben (options passed over)

| Call | Passed over | When that would be right |
|---|---|---|
| Checks return a list of problems; `describe` gives the text | `fails <Problem>` (the sketch) | if a check should stop at its first problem |
| A name kind is declared by one map field (`[OpName: Op]`) | a `names <Kind>` modifier (the sketch) | if a kind must be declared by two steps |
| The Program's name is its `let`, and every builder value has `p.name` | a string argument, `Fm("bass")` | if a name must be computed |
| Names a data file declares (`name <N> from <file>.<path>`) | ids as strings checked by `check` | if data ids must change while a Program runs |
| One max for a merged union input (both langplay legs, both rounds, wanted one per case) | a max per case, `[<Union> max <n>, <case> <n>]` | if a per-kind limit carries meaning: **Ben's taste call** |
| Derived outputs, `out <port> = <path>` | outputs as functions of the state (a seventh hook) | if an output must compute, not read |
| `text` and the views get `p`, so the state holds only what running changes | copying the Program into the state | if a view must not see the Program |
| Added a lambda and two params to the FM task | the task as the handoff named it (FM has no lambdas) | never: binding time was otherwise untested |
| Round 5 of the core adopted round 4's recommendations without a separate ruling (session 42's call) | ask Ben first | if `try` anywhere or `fail` as an expression widens the failure ruling |
| `inout` changes survive a failing callee (recommended for round 6) | a failure must carry its partial result | if Ben wants a failing call to leave no trace |
| String `<` by code point (recommended for round 6) | UTF-16 unit order, JavaScript's | if JavaScript parity matters more than UTF-8 order |
