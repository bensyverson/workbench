# Handoff: session 44 (2026-12-04)

Start with `job orient`, then this doc. It is current only if nothing has been committed after the commit that adds it. Ben asked for **Sonnet implementers and reviewers**; blind legs stay Sonnet plus Haiku.

## Next

1. **`5bzbgD`: modules7 and one run.**
   - Adopt the [modules round 6 table](2026-12-04-bench-round6-and-modules-probe-round3-findings.md):
     - the core is a prelude: your declarations and imports shadow its names, and `core.<name>` reaches them (see "For Ben" below);
     - `use "<package>"` with no braces, for qualified access only;
     - `as` on types;
     - `reads` on a stored function value;
     - one worked example, with placeholders, of a typed-name case read back.
   - Rerun `task-data-module2.md` with fresh legs. Add a core task if round 8's draft gains anything; the next one should be the scene or Lens Bench's `spots.js`.
2. **Then fold the design's revision blocks into its body** ([the design](2026-12-04-bench-native-definitions-design.md) has four revision blocks over a body that still shows the old forms). After that, write the stage 1 plan: the core's parser and checker (design section 6), under `project/agents/planning.md`.

## What landed (all on `main`)

- **Core round 6 and modules probe 3, as one run** (`7ea4bf39`; [findings](2026-12-04-bench-round6-and-modules-probe-round3-findings.md)).
  - Round 6 adopted round 5's table and added unconstrained generic functions, the generics ruling's first need. Its test was task 5, a port of Lens Bench's ray tracer, the first numeric task.
  - modules4 added names that carry a type (`name Col<T>`), union-list builder fields that keep the order across steps, `reads`, and names from a file glob. Its test was the data workbench, whose Programs decide their columns' types.
  - **Program-dependent types come from names:** the Program named its columns and read them typed in its lambdas. The module's side failed: a row's type couldn't be written, and a column of unknown type couldn't be ordered.
- **Round 7 and modules5, rerun with fresh legs** (`6ba0136b`, `d3adedc6`).
  - Optics guesses fell from 9 to 3 (Sonnet) and from 10 to 4 (Haiku). With `dot`'s order stated, both legs traced with `vec3`, and I checked Sonnet's port bit-exact by hand.
  - Data difficulty fell from 4 to 3 and from 5 to 4, and the modules shrank by a fifth and a third. Both Programs became per-table chains with bare-name origins, one `sort` over any column, and `unwrap` on cells. No string stands for a column. `0bsBsX` and `t00CMi` are closed.
- **Round 8 and modules6, with namespacing** (`5760b746`, `bc1c24c4`). Two legs on the data task with two clashing library packages. Each settled every clash, one by qualifying (`stats.min`) and one by renaming (`min as minOf`), with no guess at the rule itself.
- **Ben's pointers.** Plot's `.unwrap` became the core's `unwrap`. Fluent's filters as values are recorded as an open item for the key-paths probe.
- **Namespacing**, agreed with Ben, is recorded at the top of the design doc.

## For Ben

> **Ruled after this handoff was written** (Ben, same session): the core is a prelude, and `if let` stays out. Both are recorded at the top of the design doc. modules7 adopts the prelude rule; nothing below is still open for Ben.

- **The core as a prelude** (recommended, not yet adopted). Under the agreed rule, a package's `min` clashes with the core's `min`, so a module author renames their own exports (`minOf`). Rust and Swift let your imports shadow the prelude. Clashes between two packages stay refused. Say if you'd rather keep refusing every clash.
- **A kind that lists its types**, `name Col<T in f64, String, bool>`. It is a closed list, not a trait, so the core still has no constraints. The alternative was a `match` on the type in every module.
- **`if let` stays out.** Round 7 extended narrowing to map reads and added `unwrap`. In the rerun neither data leg reached for `if let`; Sonnet said it "never wrote `if let`".

## Reviews and tests

- **No product code changed this session.** Everything is trial drafts, tasks, leg output and findings, which the review triggers don't cover. I read every leg's files by hand at the spots each findings table cites.
- **The fast suite** passed in every commit's hook; the runs took about 30 s, at the budget's edge.
- **`npm run test:prerelease` at wrap-up:** 68 tests, 68 pass, 0 fail (77 s).

## Open

- **From session 43, unchanged:** `7D8NGV`, `liDGLz`, `px0Cfx`, `9fvyzh`, `iv5Apm` items 3 to 7, `RRM33h`, `vYDMiX`, `45JHYc`, `GRb4XQ`, `MtAuiy`, `0U1UjY`, and the stale worktrees. The artifacts were not republished.
- **`427bfc9e`**, a job-log commit, went in with an inline `-m` and no session line. It is harmless and was not amended.

## Decisions made without Ben (options passed over)

| Call | Passed over | When that would be right |
|---|---|---|
| Generic functions only: no generic records, no constraints | traits or protocols; generic records | if a port needs a generic container type |
| A column's type comes from the step that declares it, or from its lambda's result | types as values (`.column(units, f64)`) | if a Program needs types outside a fixed list |
| A kind lists its types; an any-typed read is a `<Name>.Value` that orders and keys a map | only `==` on any-typed reads; a `match` on the type | if a module must never treat columns generically |
| Narrowing reaches map reads, plus `unwrap` | `if let` (Ben asked) | if legs still stack `let` and `return none` blocks with both available |
| Builder union fields keep the order across steps (the port's merged-union rule, reused) | one field per step kind | never for pipelines; fine for unordered parts |
| The core as a prelude (recommended for modules7) | refuse every clash, the core's included | if Ben wants the core's names fixed in every file |
| The rerun repeated the same tasks with fresh legs | new tasks each round | once the drafts stop moving, new tasks test reach |
