# Handoff: session 40 (2026-12-03)

Start with `job orient`, then this doc. Current only if nothing is committed after the commit that adds this file. Ben asked for **Sonnet implementers and reviewers**.

## Next

1. **Ben rules on [the Bench priorities proposal](2026-12-03-bench-priorities-proposal.md)** (leaf `0U1UjY`): how a library function declares types (recommended: JSDoc), whose names the standard library uses (recommended: ECMAScript's), and the order of work. Evidence: [the feedback inventory](2026-12-03-bench-feedback-inventory.md).
2. Items that need no ruling: bugs and false messages (`V1hPrP`), then making what exists findable (proposal item 2).

## What landed (all on `main`)

- `scripts/bench-port`: `synth` and `grotesk` tasks with signatures faithful to the originals (entries the kit's types cannot say are `open`), emitted-JavaScript timing, and four checker holes closed (it never ran the IR verifier; `proposals.js` could flip a verdict; scale not logged; an input never varied).
- Four blind legs (Sonnet and Haiku per task), kept in `scripts/bench-port/legs/`.
- Kit soundness: two optional-value tips; optional `f32` rounding; optional-key record joins; three ways lowering made unverifiable Kernels; a widened `let` typed present but undefined (found in review of the same day's fix); unions kept where expected.

## Reviews

Reviewed: `fcfcb14a`, `2961c47a`, `b587fbce`, `0b522378`, `14c7cdb5`, `322d792a` and the join fix. **Not independently reviewed:** the second review's own fixes ("Checks the type a widened let is declared with and keeps expected unions": `kit/lower` `assign.js`, `expr.js`, `callsites.js`, `nullcheck.js`; review first), and the harness's synth, timing and merge work.

## Tests

`npm run test:prerelease`: 68 of 68 pass (94 s). The fast suite is 6,314 tests, 6,286 pass, 28 skipped, **40 to 60 s against a 30 s budget** on a loaded machine (`MtAuiy`). One `npm test` run in an agent hung in `kit/core/test/core.test.js` at no CPU for over 3 minutes; it passed alone and twice after; cause unknown.

## Open

- A record chosen between two of a union's records in a `const` or a helper, then handed to the union, is refused with a fix; keeping it legal needs field reads on such unions.
- Reviewer's finding, not filed: `proposals.js` aside, a record with several optional keys cannot be copied with one defaulted while the others stay absent (in the inventory's R rows' territory).
- `7D8NGV` (gallery build at its file limit), `liDGLz`, `px0Cfx`, `9fvyzh`, `iv5Apm` items 3 to 7, `RRM33h`, `vYDMiX`, `45JHYc`, `GRb4XQ`, as before. The artifacts were not republished this session.
- One worktree of this session is left, `.claude/worktrees/agent-a2ef2dd833ed29cee` (the main thread's shell sat in it); it is integrated and can be removed. Older stale worktrees remain.

## Decisions made without Ben (options passed over)

| Call | Passed over | When that would be right |
|---|---|---|
| Blind legs stayed Sonnet plus Haiku | Sonnet only | "Sonnet" was meant to cover test subjects too |
| Bugs found in review were fixed, Bench friction was not | file everything and fix nothing | no kit change was wanted before the discussion |
| The lens reference's `traceRay` is expected refused (it passed only through a bug) | carry a list's maximum through a union return now | the CPU-tier reference matters more than waiting for the priorities |
| A union is kept where one is expected; a record chosen earlier is refused | revert the optional-key join | the new refusal shows up in real code |

## Direction after the report (Ben, 2026-12-03)

- The proposal's two questions are reopened by a larger one: **should Bench be a JavaScript subset at all?** If it looks like JavaScript, adopt as many JavaScript idioms as possible. JSDoc types feel opt-in for types that are enforced.
- Ben liked: a new explicit front end onto the existing typed IR (types required on library functions, value records, bounded lists as values, no typing from callers). Prior art: Typed ([typed-compiler.md](https://github.com/wesen/2026-10-20--ds-js-os/blob/main/docs/typed-compiler.md); type annotations, `value record`) and LoadHigh (`../loadhigh`, a small language of its own for agents; see its notation bake-off findings).
- **Undecided (Ben): "the JavaScript you know with a few tweaks" or "a simple, easy to learn language".** Next session: write both as short drafts with no implementation, and have Sonnet and Haiku port the Grotesk outlines against each.
- Hold the standard library (proposal item 4) until this is settled. Bugs and false messages (`V1hPrP`) can still go.
- **Shared rules for both drafts (Ben, 2026-12-03):** first a quick pass on what JavaScript got wrong, avoided by refusing rather than redefining: hoisting and `var`, prototypes and inherited keys, `this`/classes, coercion, `==`, truthiness, `null` vs `undefined`, silent empty reads, default `sort`, mutating list methods, `for…in`/holes, missing semicolons, `throw`, ambient `Date`/random. Check against a catalog and against what today's checker already refuses.
- **Numbers:** no implicit casting, as LoadHigh landed (overflow); read `../loadhigh/project/design/03-types.md`. Proposed: an integer result that does not fit traps; conversions are spelled; `f32` is a declared difference from TypeScript.
- **Strings:** take Swift's lesson that the unit must be named (views for UTF-16 units and code points, integer indices); leave grapheme clusters and canonical equivalence to the host, since they follow the Unicode version and backends must agree.
- **Semicolons (Ben):** none, as in LoadHigh; a newline ends a statement and lines may not be split freely. This replaces "missing semicolons" in the shared rules.
