# Handoff: session 33 (2026-12-01)

Start with `job orient`, then this doc. Current only if nothing is committed after `8cdae2f` plus this commit.

## What landed (all on `main`, suite green; prerelease run once at wrap-up: 46 of 46 pass)

- **Dock** (`b599b2e`): the kit page's panes are dockable views in tiles (drag tabs, split by edge, gutters, "+" to reopen, Reset; saved in localStorage when allowed); Ask is a right-hand tile; each tile body is the one scroller. Artifact v6, then **v7** (`8cdae2f` plus the `downloads` capability): https://claude.ai/artifact/QwfbA39PhfUMwaHmD6va6n. **Not opened in a browser by me after v7.**
- **The pressure ladder** ([plan](2026-12-01-post-slice-pressure-ladder.md), Ben agreed to the order; root `q7rHHO`). Four blind-leg harnesses: `scripts/lens-bench-trial` (rung 1), `grotesk-trial` (2), `playground-trial` (3), `synth-trial` (6). Eight legs run (Sonnet and Haiku each), all ended with working workbenches; findings in [rung 1](2026-12-01-rung1-lens-bench-findings.md) and [rungs 2, 3, 6](2026-12-01-rungs-2-3-6-findings.md). Legs live in `/private/tmp/{p4oZnc,rIPirT,DxUdMy,FwL0Rt}-{sonnet,haiku}` (not in the repo; may vanish).
- **Kit changes from the findings:** docs (Grip value rule per kind, the argument-address grammar once in `kit/API.md` "Targets and Grips", strings in `kit/docs/lambdas.md`, `ctx.files`, `scroll`/G005); N012 now says what to change; an **Actions section in the Run view** offers a package's declared actions (`kit/page/host/action-run.js`, `action-panel.js`); a synth-checker crash fixed (`programPart`); the playground checker's padding fixed (the "opaque 4000 vs 4096" finding was the checker's bug, corrected in place).

## In flight

- **Strings design draft** (agent `strings-design-agent`, leaf `ERDqAV`): writing `project/2026-12-01-strings-design-draft.md` (str<N> in the CPU tier, plus growable lists of records, item stores, an AST arena, a bounded map). It writes only that file. If it is not back: re-dispatch from the leaf's description and Ben's ruling below. Locked worktree `.claude/worktrees/agent-a9254d6417e33e2bb` is left (its agent had background work): `git worktree remove -f -f` once it is idle.

## Rulings from Ben this session

- Sonnet implementers and reviewers, not Opus. Go as parallel as possible on the ladder.
- **Strings must be expressible, at least in the CPU tier** (the CPU tier is the CPU tier of Bench: a slot's `tier: "cpu"`; same lambdas, looser rules). Also growable lists and the pieces a playground needs. An **AST is a data structure** (an arena: a list of records with a kind tag and child indices), not a language feature; recommended, not yet ruled.

## Open leaves under `q7rHHO` (see `job ls`)

1. `ERDqAV` strings design, then a dogfood leg (Sonnet plus Haiku writing the playground parser, plus a non-game Grotesk text leg) before building.
2. `iv5Apm` kit API friction, items 3 to 7: a Grip/Control `to` without a hand-made address (and `wb show` listing addresses), a workbench placing an example's Program, a Control default from the Program, a Grammar check that reads a data file, frames that see more than the record. Both Lens legs and three others hit the first. Per the dogfood ruling, design before building.
3. `REPtl4` a typed word is lost when a Grip write-back rebuilds the part (the rebuild reruns `init`; an earlier ruling says such values are params): **a decision for Ben**, not made.
4. A leaf for the **zip fallback**: the artifact's `downloads` refuses `.glyphs` and `.wav`; wrap files in a store-only zip. Verify in the real artifact.
5. Harness follow-ups: a first-frame check in the Lens Bench checker (Haiku's first frame was empty and the checker never saw it); name the failing stage when a checker crashes (exit 3).
6. Rungs not started: 4 (page layout, needs 2), 5 (Virtual Camera, needs 1 and a ruling on derived outputs), 7 (sequencer, needs 6), 8 (path tracer, last; the GLSL emitter exists, the image pipeline does not).

## Decisions made without Ben (options passed over)

| Call | Passed over | When that would be right |
|---|---|---|
| Created root `q7rHHO` without asking (the rule says ask) | asking first | if Ben wants a different tree |
| Four harness agents in parallel, duplicating checker code | one harness, then reuse | if the duplication hurts: factor the common parts once the four are stable (they are now) |
| Actions go in a Run-view section | their own dock view | if a workbench has many actions |
| The workbench-workbench (the page declared as a Program) waits for `1TmpOf` | pulling it forward | when a second environment is wanted |
| Kept the Lens harness's "render views only" (a custom element cannot run in Node), which narrows the "view is the web" ruling for checking | element views checked in a browser | if a trial needs element views |

## Traps and cautions

- The fast suite sits at 28 to 30 s against a 30 s budget; four harnesses added about 2.5 s each in isolation. Watch it; slow harness variants belong in `prerelease/`.
- The synth fixtures and playground fixtures carry `// @ts-nocheck`; `tsconfig.json` could exclude them instead.
- `sleepy eval` is refused in the agent harness; use `sleepy shot`, `--click`, `console`.
