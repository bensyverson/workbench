# Handoff: session 34 (2026-12-01)

Start with `job orient`, then this doc. Current only if nothing is committed after the commit that adds this file. Sonnet implementers and reviewers all session (Ben's ruling); no Opus.

## What landed (all on `main`; fast suite green at 28 to 30 s; prerelease run once at wrap-up: 61 of 61 pass)

- **Dock Views menu** (`e74361a`): the "+" button never had a glyph (the "black rectangle"); each tile strip now ends in a labeled Views button whose menu toggles every view; the empty dock says how to bring views back.
- **A typed word survives a Grip rebuild** (`6925466`, leaf `REPtl4`): after a rebuild that reruns `init`, each state Control's last record is sent again, read from the input log, so replay is equal to the live run. Keyed Controls fixed in a later commit (only the keys with a queued record are skipped).
- **String stage A** (`f3bce73`): `s.utf16Codes()` and `fromUtf16Codes(xs, a, b)` in the CPU tier (Ben named them; `s.length`, slicing and indexing are not in). A CPU-tier comparison of two strings (`str` or `opt str`) costs one extra step per 256 units of the shorter. The `at`-parameter trap was a Library-selection bug (`libraryFor` now uses free names).
- **Arena and typing fixes from the dogfood**: a looping helper calling a looping helper (arity from the parse), a list a helper pushes onto is growable at the caller through any chain, an empty list typed by a later or helper push, a growable list in a returned record is capped at a bounded boundary, a record field's string literal is an **open enum** until another string arrives (`absorb` in `kit/ir/types.js` changes a type in place), `settleMutable` for recursive pushers, helper diagnostics at the helper's own line (`BuildOptions.places`).
- **Strings trial** ([scripts/strings-trial](../scripts/strings-trial/README.md), [findings](2026-12-01-strings-stage-a-findings.md)): four blind legs (playground parser and Grotesk word layout, Sonnet and Haiku) passed with no massage; after the fixes two playground reruns passed in 4 and 3 checker runs (were 5 and 8).
- **Two independent reviews** (lowering; text, rebuild, helper lines) found the enum-field regression, the recursive-helper refusal, the keyed redelivery loss and the `opt str` charge gap; all fixed and committed.
- **Artifact v9** (https://claude.ai/artifact/QwfbA39PhfUMwaHmD6va6n): dock menu, kept typed word, text in the CPU tier, review fixes. **Not opened in a browser by me.**

## What needs Ben's eyes

1. **The loop's last link (`DbO0ak`)**: open v9, try the dock, type a word and drag a Grip, then ask for two or three real changes in the Ask panel. No request results from Ben yet since v2. This is the definition of done for the slice.
2. Nothing else is blocked on a decision.

## Open, in order

- `DbO0ak` waits on item 1; then write the findings doc.
- **Unreviewed risk to review first next session**: `absorb` mutates a type in place (safe by the author's argument that one binding has one type object per pass, untested against a Bench slot sharing a type), and the verifier now accepts a `let` or list literal whose type is any `assignable` widening of its value's (`kit/ir/verify.js`). A reviewer should try to break both.
- Parked by ruling: CPU stages 3 (function references) and 4 (package functions); call-depth stays 372 (Ben, 2026-12-01); a standard library (string, date, math helpers, number-from-digits) is examined later.
- Not done from the findings: a sharper counted-loop narrowing rule (a call handed an unrelated mutable list still ends it; needs a review of `countsTo`'s aliasing argument); a typed-empty-list syntax (not built; the first-push rule covers the legs).
- Pressure ladder (`q7rHHO`): rungs 4, 5, 7, 8 not started; `iv5Apm` kit API friction items 3 to 7 (a Grip/Control `to` without a hand-made address, a workbench placing an example's Program, a Control default from the Program, a Grammar check that reads a data file, frames that see more than the record) still wait for design; `UiS8P9` zip fallback; harness follow-ups (a `--print` in the strings checker, say to write `REPORT.md` early in the leg prompt, loosen R3's text scan).
- A locked leftover worktree `.claude/worktrees/agent-a9254d6417e33e2bb` (its work is already on main): `git worktree remove -f -f` when idle. Other agent worktrees from this session may remain under `.claude/worktrees/`: remove each once `git status --porcelain` there lists nothing you want.

## Decisions made without Ben (options passed over)

| Call | Passed over | When that would be right |
|---|---|---|
| The `opt str` comparison charge is a bug fix, not "as designed" | document it as uncharged | if optional strings must stay cost-free |
| Dock: one Views button per tile strip, replacing the "+" | a single global button in the page header | if Ben wants one control |
| Keep stage A's names and surface minimal; no `s.length` | add `s.length` now | if a leg or workbench needs it |
| Reviewed only the lowering and text/run surfaces (two Sonnet reviewers), not the dock or harness | review everything | if the dock or the harness grows |
| Republished v9 by sending only changed files | rebuild all 329 | if the artifact looks stale |

## Traps and cautions

- **A zsh variable holding several words does not split** (`set -- $leg` ran nothing); write each command out. A detached `nohup … &` gives no completion notice: run each long job as its own `run_in_background` command.
- The fast suite sits at 28 to 30 s against a 30 s budget (45 s under agent load).
- A plain `node --test <one file>` skips the verifier; use `node --import ./kit/test/verify-lowering.js --test <file>` to match `npm test`.
- `job release`: an agent that forgot to release blocks `job done`; the integrator releases with `--as <the agent>`.

## Added after the handoff was first written

- **Gallery artifact** (https://claude.ai/artifact/Lu3sG2GkSNErB35zpQ1HZD, private; built by `node scripts/slice-artifact/build.js <new folder> --gallery`, published in two groups; source `examples/gallery`, committed): 12 compositions, a picker over the repo's examples and seven curated trial legs. Ben tried it: typing a word works; **glyphs are missing** (the Grotesk legs have 6 and 7 glyphs by the task's "at least six"). Filed as a leaf under `q7rHHO` (share face-level numbers across glyph calls, then a full-alphabet blind leg).
- **Ben's aim** (backlog and memory): the examples should eventually highlight impressive use cases; keep the best leg per task, not all. The gallery is a staging area.
- The legs in `/private/tmp` that were not kept (Haiku Lens Bench, playground and synth; strings round 1) are gone from the repo by choice; the reasons are in `examples/gallery/README.md`.
