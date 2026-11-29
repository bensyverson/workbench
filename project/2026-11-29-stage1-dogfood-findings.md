# Stage 1, dogfooded on the built kit: four legs

*2026-11-29, session 16, leaf `7DHAxL`. The design probe's kit arm run again on the kit at `0498acc` (named shapes and the provisional tree helpers built), Sonnet and Haiku, plus the same two models on a task that is not a workbench: a language for a printed sheet of nested boxes (`PROBE_TASK=sheet`). Records: `scripts/workbench-design-probe/runs/2026-11-29-kit-sonnet-2`, `-kit-haiku-2`, `-kit-sheet-sonnet`, `-kit-sheet-haiku`. Each leg's last `log.jsonl` line says `"ok":true` with no diagnostics (the define trial's checker, run by the leg). Read by the integrator from each `REPORT.md` and `REPLY.md` and a grep of each Grammar; the Grammars and examples were not read whole, and the legs' own one-mistake probes were deleted by them and not rerun.*

## The answer

**All four wrote the structure as a tree of named shapes, checked clean, and used the new helpers.** On 2026-11-29's first run of this arm, all three kit legs wrote the page as flat named panes and hand-wrote the tree checks ([the probe's findings](2026-11-29-workbench-design-probe-findings.md)). Given the choice, none did.

| Leg | Checks clean | Structure | `use` on a ref | `ctx.nodes` | `at: node.at` | Cost | Seconds | Difficulty |
|---|---|---|---|---|---|---|---|---|
| workbench, Sonnet | yes, 6 of 6 fit | `shapes`, 12 forms | no | yes | yes | $0.69 | 166 | 2 |
| workbench, Haiku | yes, 5 fit, 1 partly | `shapes` | `once` and `atMostOnce` | no | no | $0.26 | 374 | 3 |
| sheet, Sonnet | yes, 5 fit, 1 partly refused | `shapes` | `once` | yes | yes | $0.58 | 119 | 2 |
| sheet, Haiku | yes, 5 fit, 1 partly refused | `shapes` | `once` | yes | yes | $0.18 | 198 | 2 |

Cost and seconds: each record's `metrics.json`. The helper columns: `grep -n "shapes:\|ctx.nodes\|use:\|node.at" <run>/client.grammar.js`. The first run's difficulties were 3, 3 and 4 (Sonnet, Haiku, Fable).

"The kit's named recursive shapes and `ref(…, { use: "once" })` handled nesting to any depth and the one-box-per-story rule with almost no code of mine" (sheet, Sonnet). The Haiku workbench leg did not use `ctx.nodes` because the page called it provisional and linked a draft outside its folder; the Haiku sheet leg used it and said the same. The link is removed from `kit/API.md` (see "Fixed at once").

## The eight gaps of the first run, now

| Gap, 2026-11-29 first run | Now |
|---|---|
| A tree as an argument | Closed: 4 of 4 used `shapes` |
| Tree checks by hand (inside itself, placed twice, placed nowhere) | Closed for names: `use` in 3 of 4. The fourth (workbench, Sonnet) checks placement with `ctx.nodes` |
| A whole-Program error on the opening line | Closed: `at` used; inside a nested value three legs used `node.at` |
| A ref inside a shape | Used by all four |
| **A Grammar cannot read what a package declares** | **Open, and still the largest**: both workbench legs hand-copied the packages' declarations into a table ("the language only knows `plot`, `voice`, `keys` and `mixer`"). Stage 2's `program()` and `ctx.programs` are its answer |
| **A reference to a member of a declared thing** (`"lead.note"`) | Open: both workbench legs split text by hand. Stage 2's handles |
| A minimum on a list | Closed (`listOf` min); not reported |
| An exclusive bound | Closed; used |

## New, from these legs

For the tree helpers' revision (leaf filed):

1. **B019 cascades from a refused call** (sheet, Sonnet): when the top box was refused, every story placed correctly inside it was also "never used". A name is not unused when a call that could use it did not build.
2. **`ctx.nodes` gives nothing when any part misfits**, so a leg's own checks appear only after the B004 is fixed (sheet, Sonnet). It asked for the nodes that did fit.
3. **The line of a nested value**: B003, B004, B018 and a leg's own errors land on the builder call's line, and the writer follows `key 'down', item 2` by hand (sheet, Sonnet). This is the one thing the parked call form would give; a literal's own line at a path would too, and the page's write-back already finds it.
4. **Own words**: on B018 and B019 (`ref(ns, { use, tip })`); on a `oneOf` of exactly one key, which three legs again wrote as optional keys and a check to get their own message; on a number's `min` and `max`, whose fix line is the generic "pass a value of the shape the slot declares" where `above` says what to give.
5. **A `oneOf`'s misfit lists four forms and cuts the rest** (workbench, Sonnet, 12 forms).
6. **A key required only below the top** (`share` on a nested box, not on the root): a check, in both sheet legs.
7. **A subtree reused with names of its own** (twelve label cells): build-time JavaScript and numbered names (sheet, Sonnet). Related to the shape draft's ruling 2 (a nested value declares no name), which "Page Layout may show is wrong".
8. Smaller: a string with no minimum length; a branch of `oneOf` that is an empty object; a ref from the root to a `within` name (untested by the leg).

## What this does not show

- **One run per cell.** Four legs.
- **The legs wrote their own examples and deleted their own mistake probes.** "Checks clean" is the checker's; "each mistake is refused" is each leg's claim.
- **The sheet task says "a story is poured into exactly one box"**, which is `use: "once"` in words. The workbench task does not, and its Haiku leg found `use` anyway.
- **The pages teach shapes with the two structures the tasks have** (boxes; rows and columns), as the shape dogfood noted.

## Fixed at once

`kit/API.md` no longer calls the nested-value check provisional or links the draft: two legs could not open the link, and one would not use the helper because of it. The provisional status stays in `kit/define/README.md` and the draft.

## For Ben

1. **Tree or flat (leaf `mfCMDO`)**: the workbench language's page is a tree whose leaves name declared things. Eleven of eleven legs across three dogfoods chose it once they could. The integrator recommends ruling it so.
2. **The tree helpers earn their place**: every leg used at least one, and `use` on a ref is what the draft's question 1 asked. The integrator recommends keeping all three, and `atMostOnce` (one leg used it for a view that may go unshown), and has filed their revision from the list above.
