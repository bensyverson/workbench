# Rung 1 findings: two blind legs build a Lens Bench on today's kit

*2026-12-01, session 33, leaves `p4oZnc` (harness) and `RlH5gi` (legs). Harness: [scripts/lens-bench-trial](../scripts/lens-bench-trial/README.md), run with `scripts/lens-bench-trial/run.sh <dir> sonnet|haiku` (committed `c6e39ba`). Legs: `/private/tmp/p4oZnc-sonnet`, `/private/tmp/p4oZnc-haiku`; transcripts there, not kept in the repo. Pictures: rendered by serving a copy of the kit and each leg through the kit page (`node scripts/serve/serve.js`) and `sleepy shot`.*

## Result

**Both legs passed the checker with no violations, and both pictures are a working Lens Bench.** Sonnet: 32 turns, 253 s, $1.10, self-rated difficulty 2, four checker runs. Haiku: 41 turns, 372 s, $0.55, difficulty 3, five checker runs. Each built a Dialect, Grammar, runtime, UI, two views (cross-section with rays and a Grip per surface; a ray-fan x/y chart in its own SVG), a glass catalog read from a JSON data file, a `sensor` param, a Controls panel and a docked `workbench.js`, with EFL and BFL matching an independent trace (Double Gauss 99.913 / 65.329, Sonnar 100.030 / 48.366). Scaling the catalog's numbers moved the EFL, so the catalog is data.

So the sketch's first two requirements (a lens as data with materials, a live cross-section and a performance tab) need **no new kit capability**: the "view is the web" ruling carried an x/y chart with no chart feature. The pressure on the kit is ergonomics, not capability.

## What both legs hit (independently)

| # | Finding | Sonnet | Haiku | Kind |
|---|---|---|---|---|
| 1 | A `length` Grip: `axis` is listed optional in `define/README.md` but U018 requires it; the rule that turns a pointer position into a value is not stated | yes | yes | docs bug, plus a missing rule |
| 2 | A Grip's `to` must be written by hand as `arg.<tag>.surface#<k>:0.radius`, where `<tag>` is the Program's opening name; no command lists addresses (`wb show` does not); a `to` lambda cannot build the index | yes | yes (cost a checker run) | API gap |
| 3 | A Control's `value` is a literal in the UI, so it duplicates the Program's own default (the f-number) and silently disagrees | yes | yes | API gap |
| 4 | A workbench file cannot place an example's Program, so the lens is written twice | yes | yes | API gap |
| 5 | A Grammar check cannot read the package's data file: an unknown glass code is found only at run time, as a plain `Error` | yes | yes | API gap |
| 6 | `ctx.files.<name>` shape (parsed JSON) is undocumented; the `init` context table omits `files`, so Haiku computed in `step` and its first frame is empty (EFL 0.000) | partly | yes | docs bug |
| 7 | `frames.extent` sees only the record, so the cross-section cannot frame the paraxial image plane: Haiku's first lens is clipped at the left edge | yes | seen in its picture | API gap |

## What the checker does not see (found by looking)

- Haiku's first frame shows EFL 0.000 and an empty cross-section until the run steps; the checker plays steps first. A first-frame check would catch it.
- Haiku's elements are bare surface curves, not closed lens outlines; Sonnet's are filled elements with a labeled stop and image plane. The checker reads markup as text, so "is it a lens" is by hand, as its README says.
- Both are single-meridian, paraxial-plus-exact rays: honest for a first slice. No MTF, no optimizer, no live catalog (all outside this rung).

## What follows

- Kit leaf for findings 1 to 6: docs fixes first (1, 6), then the API changes in the order they cost the legs (2, 4, 3, 5). Finding 7 with the view-frame work.
- Harness leaf: add a first-frame check to the Lens Bench checker; and rerun after the docs fixes to see the difficulty fall.
- The rung was easy. A ladder rung that passes at difficulty 2 for both tiers is evidence the kit is sound for this shape, and a reason to spend the next effort on rungs that need new seams (rungs 2, 3, 5, 6).
