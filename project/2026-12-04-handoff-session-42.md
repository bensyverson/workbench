# Handoff: session 42 (2026-12-04)

Start with `job orient`, then this doc. It is current only if nothing has been committed after the commit that adds it. Ben asked for **Sonnet implementers and reviewers**. Blind legs stay Sonnet plus Haiku.

## Next

1. **`0bsBsX`: design Programs, Dialects and Grammars in native Bench, then probe it.**
   - Start from [the sketch](2026-12-04-bench-native-definitions-sketch.md). Ben's direction: one language; the Dialect/Grammar split dissolves into one module; no stringly typed definitions; no inertia.
   - The design covers the eight pieces of sugar, binding time (the chain runs at build time, a slot's lambdas at run time), and how a module replaces `defineDialect`, `defineGrammar` and `defineRuntime`.
   - Probe it with blind legs, Sonnet and Haiku, each writing one Dialect and one Program from a one-page description: the FM synth, and the playground's `langplay` as the non-game leg.
2. **`m6U61N`: round 5 of the language draft, then task 4 (the PEG runner).**
   - What round 5 adds: [round 4's recommendations](2026-12-04-bench-language-trial-round4-findings.md):
     - `try` in any expression;
     - `fail(…)` as an expression that never gives a value, so `?? fail(…)` works;
     - the `inout` pattern with one state record;
     - `fails <E>` shown;
     - spaces in placeholders that touch an operator.
   - Task 4: `peg-run.js` plus the branch in `analyze.js`. It tests `fails <E>` where a caller branches.
   - These two leaves feed the same reference, so the design in 1 may reshape round 5.
3. **`2wfgZM` (issue):** package-alone presets of packages that only step on demand still show a scrubber. Recommended fix: the page decides at load, from the runtime clock.

## What landed (all on `main`)

- **[The Bench foundations](2026-12-04-bench-language-foundations.md):** answers to Ben's ten questions, from LoadHigh's record and published prior art, with sources.
  - Every call is ruled: values only; optionals narrowed in place; the GPU within a stated tolerance; generics designed now and shipped at first need; the timeline follows the clock.
  - Section 11 covers lowering:
    - emit LoadHigh for the Game Boy (Ben);
    - platforms written once per target: audio plugins, macOS apps, Xcode projects (templated downloads start with a SwiftUI app and a CLAP plugin of the FM synth), terminal tools.
- **The timeline follows the clock source** (`2caec632`, built by a Sonnet agent, integrated and read in full):
  - a clock-`none` run keeps only its start checkpoint, and the page hides the transport and the scrubber;
  - replay and hashes are tested;
  - Grotesk, Lens Bench and glue/compare now declare `.clock("none")`.
- **Trial rounds 3 and 4** ([round 3](2026-12-04-bench-language-trial-round3-findings.md), [round 4](2026-12-04-bench-language-trial-round4-findings.md)): the calculator evaluator. Ben's typed failure (`fails` / `fails <E>`, `fail`, `try`) took the failure plumbing from 11 and 34 lines to 0 and 1.
- **Backlog:** platform exports (un-park when the C export lands); Bench as its own repo (un-park at a second consumer, a frozen edition 1, or suite strain).

## Reviews

- **The timeline change** was reviewed by the integrator's full read of the squashed diff (about 220 lines; delegation.md step 7). No separate review: under the review-major-changes-only rule, it was small and fail-safe (it hides UI and skips checkpoints that only rewind reads).
- **Everything else** this session is design documents and trial material, which the review triggers don't cover.
- **Ports checked by hand:** every trial port's risky spots (messages, limits, −0, operator pairing), listed in each round's findings.

## Tests

- The fast suite ran in every commit's hook and passed: 6,295 tests after the timeline change.
- `npm run test:prerelease`: see the result below.

## Open

- From session 41, unchanged: `7D8NGV`, `liDGLz`, `px0Cfx`, `9fvyzh`, `iv5Apm` items 3 to 7, `RRM33h`, `vYDMiX`, `45JHYc`, `GRb4XQ`, `MtAuiy`, the stale worktrees. The artifacts were not republished: no artifact changed.
- `0U1UjY` (the priorities' type declarations and library names) is still held behind the language, and is now behind `0bsBsX` too.

## Decisions made without Ben (options passed over)

| Call | Passed over | When that would be right |
|---|---|---|
| Call 2 (optionals) read as narrowing in place | `if let` only | Ben confirmed it ("not fight City Hall") |
| `removeFirst()` and `removeLast()` trap on an empty list, like `xs[0]` | `while let`, `drain()`, an optional `removeFirst` | if trapping draws real bugs in ports |
| The calculator evaluator as task 3 | the scene or lens task | if the shape needed had been numeric |
| Round 4 reran the same task | a new task | if round 3's fixes hadn't needed a like-for-like comparison |
| `try` in any expression and `fail` as an expression of a type with no values, to be adopted in round 5 without a separate ruling | ask Ben first | if either looks like widening the failure ruling rather than refining it |
| Glue/compare moved to `.clock("none")` by the agent | leave it on `display` | if a part of it is meant to tick |
