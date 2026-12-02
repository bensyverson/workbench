# Handoff: session 35 (2026-12-02)

Start with `job orient`, then this doc, then [dogfooding](dogfooding.md) (our process) and [the options doc](2026-12-02-composition-and-friction-options.md). Current only if nothing is committed after the commit that adds this file. Sonnet implementers and reviewers all session; no Opus agents.

## What landed (all on `main`)

- **Ben's one real request, and what it found.** "make two rovers and make them both add to the tally" failed in the published survey. Reproduced as S112 (an input takes one wire) in [the try findings](2026-12-02-slice-try-findings.md). Closed `DbO0ak` (criterion waived) and so the thin slice.
- **Seven blind glue legs** ([draft](2026-12-02-composition-glue-draft.md), [findings](2026-12-02-composition-glue-findings.md)): fan-in was not the fix for any of five tasks; three reach into a package. The draft's recommendation was wrong and is marked corrected; the findings' own recommendation converged too early and is marked superseded.
- **Options doc** ([composition and friction](2026-12-02-composition-and-friction-options.md)): thirteen behaviors the legs and builders wanted, every way to enable each, what covers several, a staged path. **Read it before designing glue or extension.**
- **Process captured** in [project/dogfooding.md](dogfooding.md) and linked from the dogfood ruling in AGENTS.md: Ben's philosophy (a leg's guess is friction in our context, not a spec; diverge, then converge) and the cadence (gang changes into one combined run).
- **Site probe family** (`359c099`): the survey's ground declares probes by name (an `each` port family); `examples/survey/two-rovers.workbench.js` has two rovers, one ground, one tally. The old bare `ground.in.probe` wire is gone. **Known gap:** both rovers share one drive Control (same keys).
- **Request suite** (`3ba7c2b`, [scripts/request-suite](../scripts/request-suite/README.md)): 13 requests, `plan` and `score`, no model calls. `survey-distance-points` is the one expected failure and its reason is an unverified guess.
- **Review of `absorb` and the verifier's widening** (`9f68773`): two real breaks found and fixed (a record let and the list that took it ended with different types; a `let` could widen a growable list). Not fixed, a design question: a ternary of two struct literals with different strings, and one helper parameter given records with different literals, are refused (L003, L014). The `cap` rule (`verify.js` near line 489) was not probed.
- **Demo-complete examples** (job `rWcohn`): playground (`7e097a7`), FM synth (`4681b17`), Lens Bench (`0585c9f`), Grotesk (`64bd90a`, 70 glyphs and 15 face params; its [REPORT](../examples/gallery/grotesk/REPORT.md) has the shared-number finding), each written against its own `COMPLETE.md` checklist, each with a `REPORT.md` listing kit gaps. Grotesk: see "In flight".
- **Kit friction fixes** from those builds: package tests now see data files, action buttons in each part's panel, unframed views fill their cell (`7eb91c4`); judging bound inputs no longer rebuilds per value (`a16c8b0`: profiling showed the cost was re-walking the syntax tree, not rebuilds; lens-bench `wb check` 18.6 s to 2.5 s, fm-synth about 9 min to 10 s).
- **Survey artifact v10** (https://claude.ai/artifact/QwfbA39PhfUMwaHmD6va6n) carries the probe family, the judging fix and the action panel. Not opened in a browser by me.

## In flight

- **The live gallery is in a mixed state.** The gallery artifact (https://claude.ai/artifact/Lu3sG2GkSNErB35zpQ1HZD, now version 3) has the new picker page and kit files, but only the first of four file groups of the new build: the platform refuses more than **511 files in one version** and the new build is 1,002 (a package copy per preset entry: lens-bench 4, grotesk 11). Its new entries probably fail to load, and the old trial folders are still there. Agent `gallery-slimmer` (worktree, leaf not filed) is making the build serve each package once and, if needed, trimming to under 500 files; when it returns, integrate it (squash, read the diff), rebuild, and continue the publish with agent `aca2b2b5ec3346444` (it holds the context; `SendMessage` it): publish the page plus the files in two or three calls, then map the old `gallery/*-sonnet` and `grotesk-haiku` paths to `null`. Do not leave the gallery in this state.
- **Grotesk landed** (`64bd90a`; `LjsiA3` and its parent `rWcohn` closed). It was integrated by squash; the gallery README had committed merge markers from the FM synth integration (fixed in `4bf7428`). **Check `git diff --cached` for `<<<<<<<` after every squash, in every file, not only the one that reported a conflict.**

## Prerelease

`npm run test:prerelease` at wrap-up (2026-12-02, after Grotesk): 61 of 61 pass.

## What needs Ben's eyes

1. Open survey v10: type, drag a Grip, ask for the two-rover change in the Ask panel (it should now be doable), and try the action buttons in a part's panel (Parts tab).
2. The options doc's staged path: derive-on-a-wire before a glue part, cheap fork before an extension mechanism. Say if either should flip.
3. Open the new gallery examples (Lens Bench, playground, FM synth) and say what is missing from "demo-complete". Nobody has listened to an FM preset.

## Open, in order

- **Next dogfood batch (ganged):** a derive on a wire (a pure lambda over a wire's record) and delayed reads as the answer to B2, B3 and B6, then the glue tasks T2, T3 and T4 again with non-game legs; the family pattern documented in START.md and API.md with a placeholder. Not built: glue, derive, extension.
- **Keys for two instances:** a keyed Control per instance, or a workbench-level key map (B8).
- **Remaining kit gaps from the three reports** ([lens-bench](../examples/gallery/lens-bench/REPORT.md), [playground](../examples/gallery/playground/REPORT.md), [fm-synth](../examples/gallery/fm-synth/REPORT.md)): `wb run --input`, state-driven `choice` options, a Control `value` from the Program, marks and a caret in a text Control, structural edits from the page (insert or remove a call), a layout placement for an action, a `wb preview` for render views, `extent` that reads run state, importing a package example into a workbench file, the CPU tier's string operations.
- Jobs still open: `ZCmx1W` (package extension design; now informed by the options doc), `iaw7uQ` (fork and notices), `3OswS4` (folded into Grotesk), the CPU tier stage 1 follow-ups (`wCaxl0`), and the pressure ladder's rungs 4, 5, 7 and 8.
- **Stale worktrees:** fifteen `.claude/worktrees/agent-*` folders from earlier sessions remain with uncommitted files (their work was integrated by squash); remove each with `git worktree remove -f -f <path>` after a look, and delete its `worktree-agent-*` branch.

## Decisions made without Ben (options passed over)

| Call | Passed over | When that would be right |
|---|---|---|
| Closed `DbO0ak` with `--force-close-with-pending` at Ben's word | leave it open | if a findings doc of requests is wanted later |
| Fix the site with a port family before any kit mechanism | build extension first | if a family cannot be declared by a person composing |
| Retired the bare `ground.in.probe` wire | keep both forms | if old workbench files in the wild matter |
| `survey-distance-points` stays an expectFail on a guess | remove it | if a leg shows it is not a failure |
| Left the L003 and L014 refusals for a ruling | allow records with differing literals | if agents keep hitting them |
| Did not clean the old worktrees | remove them | at the next quiet moment |
| Stayed under the context line with Sonnet agents and one main-thread design pass | more parallel agents | when builds are cheap and the files disjoint |

## Traps and cautions

- **A chained `git commit; git worktree remove; job done` hid a failed commit.** Run each step on its own and check the exit status before cleaning up.
- **macOS `sed -i` needs an empty suffix argument**; use Python for in-place edits.
- **Subagents cannot write `REPORT.md`** (the harness refuses it): ask for it in the final message and save it yourself.
- **A `preset` entry in `gallery.json` takes the package folder as its path**; the request suite reads a workbench by `path`, not by gallery name, for those.
- Artifact publishes of paths you have not listed or read are refused: list the files (`action: "list"`, `scope: "files"`) first.
