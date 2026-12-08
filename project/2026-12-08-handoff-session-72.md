# Handoff: session 72 (2026-12-08)

Start with `job orient`, then this doc. It is current only if nothing was committed after the commit that adds it.

## Headline

`wb run` is whole: the CLI, and every verb of the shared table built headless (book verbs and `set` at T, gestures and `expect`, audio and shots, layouts), each reviewed, with the review fixes landed. The Claude.ai probe settled the CDN loader and the README's fetch wording. The guide trial's judge is rubric 3. **Next: the `wb run` follow-ups below, then the live dogfood `8m9cs5`.**

## What landed (4c705e11..HEAD)

| Commit | What |
|---|---|
| 489102b6, cc121718 | reviews of the headless page (rev72b: probes; clock and audio filed as ZpO3pY) and of cross-type comparison (rev72a: a non-name index read as one name, fixed); scripts/claude-ai-probe/ |
| c0b2fac3 | `wb run` CLI (3fqMo7): shared gather with `wb bundle`, the batch rule from the library, `--json`, `--package`, exit table |
| b6672033 | book review leftovers (3DurQH): numbered anchors, M018, parts and clock from the composed workbench, a quadratic link scan made linear |
| 10bcbf00 | guide-trial judge rubric 3 (GpqELv): Program file, then packages as supporting machinery; check.sh's workbench test fixed |
| d9e13427 | `layouts` (MkqxVX): dock, pane sizes, panel findings per size; WB007 a warning only for `.fit`/`.px(n)` faults |
| 79d66eac | audio levels, shots, the clock as a total of seconds (ZpO3pY, uIN1DL) |
| 52f6b2dc | gestures and `expect` (Qbg9Gf) |
| 4b7b4460 | the book's verbs headless, replay of a record holding an edit, wb run writes `record`/`shot` files (Fl5SWS) |
| d815c878, 7f9f9c4b, 8a354638 | reviews rev72c, rev72e, rev72d: eight small fixes (expect value= on a String, a control with no form, --json warnings, unwritable files, the silence-warned flag, a swallowed hold bound, the layouts cell's border) |

Docs: [Claude.ai probe findings](2026-12-08-claude-ai-probe-findings.md); a probe line in the bootstrap design's fork rulings; a `rule:` entry in project/gotchas.md (an agent cannot merge main into its branch: the integrator's snapshot trick).

## Decisions made by the main thread (for Ben to check)

- **`file=` paths** (`record`, `shot`): written as named, relative to the current folder, no `--out` confinement. Pick confinement if scripts will come from untrusted sources.
- **An unparseable script line exits 2** (usage wins over 1), and it also cascades like a failed act.
- **An absurd move** (over an hour in one `wait`/`@T`, or a `control hold=`) is refused as WB025, not counted as a budget (exit 3 stays unreachable).
- **One failed-expect code**, WB026, across `expect` and `expect audio=`.
- **A headless view's box** is a fixed 600 px wide; a point hits the nearest gesture element within 12 px (headless has no layout).
- **Shots of a view with an HTML root** are `.html`, not `.svg`; a GPU surface is noted as not drawn (its shader IR is out of the run's reach).
- **Judge rubric 3** over rubric 2: rubric 2 hid packages and LEARN fell 3.54 to 2.83.
- **A record that edits a package file** should carry the package texts (CkayRv, not built).
- **One view spelling**, `<part>.<view>` as the book writes it (UWngXD, not built).

## Next, in order

1. `wb run` follow-ups, small, one agent: `llw3rt` (held pointers across a rebuild, click after drag: probe each against web/dom.js), `fHpOpW` (look window, pitch wording, shot names), `UWngXD` (one view spelling), `CkayRv` (package-file replay), `poT0Vw`, `RlenCK`.
2. `ddF8J6` (`wb run --book`: the page's book from `book/`), `Y8GmX9`, `o6ByIY`, then the live dogfood `8m9cs5`.
3. `pIvkKc` (judge: three calls per leg, the median), then the arm A rerun.
4. `Pwfq8T` (played params reach views), `Z6tc9c` (open a chosen pub let), `ohaYF2` (hex in the book's numbers).
5. The book's second half (`AdtNby`), `ypfWEI`; the CDN loader `7I6SDe` needs Ben's npm account and yes.

## Open

- **Hook timing**: `cargo test` 90 s per commit at load, over the 30 s budget.
- **Fresh worktrees have no wasm core**: every agent reports wb-cli's 2 `bundle_core` tests and ~126 npm tests failing there; known, but it hides real npm failures in a worktree.

## Prerelease at wrap-up (after 8a354638)

`npm run test:prerelease` exit 0: test:kit 5,270 (5,243 pass, 27 skipped, 0 fail); prerelease JS 710 (710 pass); Rust ignored tests (`--ignored --skip red_probe_`): 40 pass, 0 fail.
