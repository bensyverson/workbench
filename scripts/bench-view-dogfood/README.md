# bench-view-dogfood

The stage 3 dogfood (leaf `XhmmRr`, kit leaf `m1WBRI`): blind legs write the views of a package in Bench, as [VIEWS.md](../../kit/bench/VIEWS.md) says: views drawn as typed nodes, handles a person drags (Grips), Controls, a panel. Two non-game tasks from [the wb-ui plan](../../project/2026-12-06-wb-ui-plan.md): **Lens Bench** (`lens`: a cross-section in millimeters with a Grip on each surface's radius and semi-diameter and each gap's thickness, a spot diagram, a prescription table with a clickable row) and **the PEG playground** (`peg`: a recursive syntax tree, a source box bound to a text Control with the error's place marked, a rules list). Process: [project/dogfooding.md](../../project/dogfooding.md). Built after [bench-wb-dogfood](../bench-wb-dogfood/README.md), whose layout it follows.

**A departure from the leaf's text.** The leaf says a leg reads `kit/START.md` and `kit/API.md`. They teach the retired JavaScript kit and are not given; a leg reads `LANGUAGE.md`, `MODULES.md` and `VIEWS.md` of `kit/bench/` instead, with `rules.md`, its task and its folder (VIEWS.md leans on `kit/API.md` in places: legs are told to say where).

**VIEWS.md is stand-ins today.** The `ui` block does not parse: a view is a top-level `pub fn <name>(st: <State>, p: <Program>, v: View) -> Node` (`Box` for a panel), a frame's extent a top-level `pub fn … -> Extent`, a Control a top-level `pub let <input> = Control().<kind>(…)`, a target the path it will be. `check.sh` finds views and extents by those signatures (`run-views.mjs`), so it must change when the `ui` block lands. The `view` package is not built in: `setup.sh` copies `kit/bench/packages/view/` into each leg's `packages/`.

## Files

| Path | What |
|---|---|
| `LEG-PROMPT.md` | the brief, one per leg |
| `rules.md` | the rules, the work loop and the report's fourteen sections (the last one rule by rule on VIEWS.md, with a prediction of the render check) |
| `tasks/lens.md`, `tasks/peg.md` | the tasks, in the gallery's terms ([lens-bench](../../examples/gallery/lens-bench/COMPLETE.md), [playground](../../examples/gallery/playground/COMPLETE.md)), with no syntax and no example code; they name the fixture's own states, inputs and frames |
| `kits/<task>/packages/<name>/` | the fixture packages, real manifest packages (`wb-package.json`, hashed): `lens` has `lensbench` (Program `Lens`, state `State`, input `choose`, frames `section` and `image`; programs `doublet`, `singlet`), `peg` has `langplay` (Program `Play`, recursive `Tree`, inputs `edit` and `select`, frame `text`; programs `sum`, `nested`, `broken`, `blank`). Each has the gallery package's state shape and a stand-in body (a thin-lens sum; a parser of numbers, `+ - *` and parentheses), and exports `initial(<program>)` and a stepped state (`chosenRow`, `typed`, `chosenNode`) |
| `kits/<task>/kit-check.bench` | `use`s the kit's `view` and the fixture: check.sh checks it, so both load |
| `setup.sh <task> <model>` | makes `legs/<task>-<model>/` from the kit plus a copy of the kit's `view` package, and writes `.kit.sha256` |
| `check.sh <leg folder>` | the kit's files unchanged (sha256); every other top-level `.bench` checks; `<task>.bench` checks clean (any finding fails, with its tip); then `run-views.mjs` |
| `run-views.mjs` | finds the leg's views, panels and extents; writes `zz-drive.bench` (deleted after) that calls each on the fixture's states; runs each with `wb bench run`; prints a `TALLY` per view and state (nodes, depth, tags, gestures by kind and Control), an `EXTENT` per extent function, and a `FINDING` for a view that does not run, one that returns next to nothing, two siblings with one key, and each thing the task demands that the nodes do not show |
| `rehash.sh` | refills the fixtures' manifests after an edit (`wb package hash` on each) |
| `reference/lens.bench`, `reference/peg.bench` | the builder's reference solutions that check.sh passes. **Kept out of every leg's reading list** (the prompt names the files a leg may read); copy one into a leg folder to test the kit, and delete the folder |
| `legs/<task>-<model>/` | each leg's file and `REPORT.md`; the folder does not exist until `setup.sh` makes it |

## What check.sh checks

Per run, in order: the kit's files; every other `.bench` of the folder; `wb bench check <task>.bench`; then each view on each state. `FINDING`s print last; the exit is 1 on any.

What each task holds a leg to (from the nodes, per state; the tally lines let the reader see the numbers):

- **`lens`**: at least two views or panels; Grips on the doublet, and more of them than on the singlet (a handle per surface and gap; 11 is the full set, fewer is a NOTE); at least 4 `send`s on the doublet (a click per row); the doublet's output differs once row 2 is chosen; a Control declared.
- **`peg`**: a `play(<input>)` on a native control; `send`s on the tree, more for the `nested` source than for `sum`; a deeper element tree for `nested` than for `sum`; some view paints more elements (a color, background, class or style) on `broken` than on `sum`; the output differs once a node is chosen; no `send` for the blank source; a Control declared. A panel is not required (a NOTE when none).

It cannot say: a Grip's target or axis (VIEWS.md's `Path<T>` is not a type; the tally keeps only the move's kind), a Control's record type, or what the render check will (frame rules, an attribute on the wrong tag, W007/W009/W012). The extent passed to every view is the first extent function in the leg's file, or `none`. **The leg's report is the data**; its fourteenth section predicts what the render check and paths will say, to be compared once they are built.

## Dispatch

1. `cargo build -p wb-cli --release` in the main checkout (the legs share `target/release/wb`; `$WB` overrides it).
2. `scripts/bench-view-dogfood/setup.sh <task> <model>` for each leg: Sonnet and Haiku on each task, never Opus.
3. Start each agent with this pointer: "You are a blind leg of the stage 3 dogfood. Open /Users/ben/git/workbench/scripts/bench-view-dogfood/LEG-PROMPT.md, copy the fenced prompt with `<leg>` replaced by `lens-sonnet` and `<task>` by `lens`, and follow it exactly. Read nothing else in the repository that it does not list."
4. Save each final message as `legs/<leg>/REPORT.md`. Run `check.sh` on each folder yourself: a leg that says it passed and did not is a finding.

## Reading the legs

Per [dogfooding.md](../../project/dogfooding.md): a leg's guess is friction in our context, not a spec; diverge before converging. Count `GUESS:` and `STRAIN:` lines (`grep -c`) and the `TALLY` lines per leg. Read each file against its task by hand: the script tallies, it does not judge a drawing. Findings go in a dated doc under `project/`.

## What could tilt it

- **The fixtures make some answers easy to copy.** `Choose` has a ranged `row` (`int in 0...15`), so a computed row needs `.clamped()` (`[gesture.send]`); `Tree` is recursive, which forces a recursive function; the lens state holds each vertex so a view need not sum thicknesses. A leg that does these did them from VIEWS.md and LANGUAGE.md, but the shapes were chosen to need them.
- **The tasks ask for things the check counts**, so a leg may write to the count (a handle per surface) rather than to the person. Read the drawing, not the tally.
- **Nothing here exercises the paths or the render check.** A Grip on a computed target (H011), a `.text` with no `at` in a framed view (W007) and a bound range outside its target (W009) pass today; the leg's predictions are the data.

## Traps

- **`wb package hash` is refused for a worktree-isolated agent** ("runs a string through hash") → run it through `rehash.sh`, which the harness lets through. (confirmed 2026-12-06)
- **check.sh fails K006 after an edit to a fixture** → run `rehash.sh`; the manifests hold each file's sha256. The copy of `view` that setup.sh makes carries the kit's own manifest. (confirmed 2026-12-06)
- **A worktree has no `target/`** → `CARGO_BUILD_JOBS=8 cargo build -p wb-cli` there and set `WB=<worktree>/target/debug/wb`, or build release in the main checkout. (confirmed 2026-12-06)
- **check.sh says "no view found" for a view that exists** → `run-views.mjs` matches `pub fn <name>(<st>, <p>, <v>: View) -> Node|Box` on one line each; a signature over several lines or without `pub` is not found. (confirmed 2026-12-06)

## Runs

- **Kit proof, 2026-12-06 (debug `wb`, commit `5dddcdc9`):** the reference solutions pass: `reference/lens.bench` (3 views and a panel, 2 extents, 12 Grips on the doublet, 4 row clicks) and `reference/peg.bench` (tree 10 clicks on `sum`, 16 on `nested`; source box bound to `edit`; rules panel). Broken ones fail: a lens file with no Grips and a view that indexes past its list exits 1 with 7 findings (the trap, no Grip, no clicks, no change on choosing a row, no Control); a peg file of one `pre` exits 1 with 6; a peg file with a misspelled attribute and state field exits 1 with 4 checker findings, each with its tip, and runs no view; an edit to `kit-check.bench` in a leg exits 1 naming it.
