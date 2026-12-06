# bench-wb-dogfood

The stage 4 dogfood (leaf `7EzfFN`): blind legs write a workbench file in Bench, putting two or three packages together as [WORKBENCH.md](../../kit/bench/WORKBENCH.md) says, against fixture packages that have the port surfaces of the gallery's. Three tasks: the designed camera (`camera`: a lens design and a scene, two edges, a delayed focus request), the survey (`survey`: a site, a rover and a tally, a port per declared name, a renamed field, 2-D frames placed by offsets) and a typeface with two proof sheets (`typeset`, the non-game task). Process: [project/dogfooding.md](../../project/dogfooding.md). Built by the same plan as [bench-pkg-dogfood](../bench-pkg-dogfood/README.md), the stage 2 dogfood.

**The kit checks a workbench file like any Bench file** (the handles landed in leaf `sm4O4Z`, session 55), but not yet its composition (leaf `3UM9Wl`; WORKBENCH.md, "What does not check yet"). So `check.sh` cannot say a leg's wires and edges are right; the leg's **report is the data**, and the composition check will be compared with the legs' predictions (report section 13).

**A departure from the leaf's text.** The leaf says a leg reads `kit/START.md` and `kit/API.md`. Those describe the retired JavaScript kit (a `workbench("x").part(...).wire(...)` call chain and `export default`), which would teach the wrong thing. A leg here reads `LANGUAGE.md`, `MODULES.md` and `WORKBENCH.md` in `kit/bench/` instead, with `rules.md`, its task and its folder.

## Files

| Path | What |
|---|---|
| `LEG-PROMPT.md` | the brief, one per leg |
| `rules.md` | the rules, the work loop and the report's thirteen sections (the stage 2 twelve, with the stage 4 ones in place, and a rule-by-rule section on WORKBENCH.md) |
| `tasks/camera.md`, `tasks/survey.md`, `tasks/typeset.md` | the tasks; each says what to compose in the gallery's terms and each port's intended frame in a table, with no syntax |
| `kits/<task>/packages/<name>/` | the fixture packages, real manifest packages (`wb-package.json`, hashed): `camera` has `lensbench` and `scene`; `survey` has `site`, `rover` and `tally`; `typeset` has `grotesk` and `setter`. Each is a language (builder, records, `language` block with `clock`, `init`, `step` and `text`) with the gallery package's port surface and a stand-in body; each file declares its frames and tags its ports with them (`frame`, `<T> @ <F>`; a unit imported from the kit's `units`). The bench-check and bench-eval tests read these packages too |
| `kits/<task>/kit-check.bench` | `use`s every package of the kit and the kit's two (built in): check.sh checks it, so the fixtures are proved to load |
| `setup.sh <task> <model>` | makes `legs/<task>-<model>/` from the kit and writes `.kit.sha256` (`use "workbench"` and `use "units"` are built in: a folder of either name with other text is refused, `A078`) |
| `check.sh <leg folder>` | the kit's files unchanged (sha256); every other top-level `.bench` checks; the workbench file `<task>.bench` exists, **parses** and holds a `pub let <name> = Workbench()`; fails on any other finding of the checker, printed with its tip |
| `rehash.sh` | refills the fixtures' manifests after an edit (`wb package hash` on each) |
| `legs/<task>-<model>/` | each leg's file and `REPORT.md` (the final message, saved by the main thread); the folder does not exist until `setup.sh` makes it |

## What check.sh checks, and what it cannot

Parse errors are separable from check errors: a finding whose code starts with `E` is a parse error (`E001`, `E005`), `K` is a package that did not load (a stale hash, a missing package), and the rest (`A`, `B`, `S`) are the checker's: names, types, handles, frames, a part no workbench takes (`B020`). A file that does not parse reports only its `E` findings (the checker stops there). check.sh fails on `E`, `K`, a missing `Workbench()` chain and **every checker finding**, printing each with its tip and a note when the checker offers an edit. Until session 55 the handles were stand-ins and check.sh split their noise (13 to 20 findings a run, which all six round 1 legs named as misleading) from real findings; the stand-ins are gone and the split with them. A leg that passes has written a file that checks; whether its wires and edges compose is the composition's (leaf `3UM9Wl`).

An empty workbench file (only `bench 1`) parses and fails for having no `Workbench()` chain; a zero-byte or truncated one fails with its `E` finding; a missing one fails by name. Verified 2026-12-06.

## Dispatch

1. `cargo build -p wb-cli --release` in the main checkout (the legs share `target/release/wb`; an older binary lacks verbs and some checks the fixtures need, so rebuild first).
2. `scripts/bench-wb-dogfood/setup.sh <task> <model>` for each leg: Sonnet and Haiku on each task, never Opus.
3. Start each agent with this pointer: "You are a blind leg of the stage 4 dogfood. Open /Users/ben/git/workbench/scripts/bench-wb-dogfood/LEG-PROMPT.md, copy the fenced prompt with `<leg>` replaced by `camera-sonnet` and `<task>` by `camera`, and follow it exactly. Read nothing else in the repository that it does not list."
4. Save each final message as `legs/<leg>/REPORT.md`. Run `check.sh` on each folder yourself: a leg that says it passed and did not is a finding.

## Reading the legs

Per [dogfooding.md](../../project/dogfooding.md): a leg's guess is friction in our context, not a spec; diverge before converging. Count `GUESS:` and `STRAIN:` lines (`grep -c`). Compare each leg's section 13 predictions with what the real check says once the handles leaf lands. Findings go in a dated doc under `project/`.

## What could tilt it

- **Nothing judges the composition yet.** A leg that writes a wire the exact-fit rule refuses (`[wb.wire-fit]`), a loop with no delay or an edge between the wrong frames passes `check.sh`. Read the file against the task by hand.
- **The tasks name each port's frame in a table**, which the packages' tags now state too; a leg that gets an edge's direction or scale wrong is a finding on `[wb.edge]`, which only the composition will refuse.
- **The fixtures make some answers easy to copy.** The camera's `focusAt.to` against the scene's `focusRequest.distance` forces a `.rename` and a loop; the survey's tally takes `at` so the exact fit holds; the two sheets read one slider. A leg that does these things did them from WORKBENCH.md, but the shapes were chosen to need them.
- **The camera's frames are only half meters.** The scene's `lens` input is millimeters in `focal` and `sensor` and meters in `focus` (as the gallery's), not meters throughout.
- **Known mismatches a leg will hit, from the checker at commit `515ac22e`**, now fixed except one: `[wb.part-let]` (a part `let` needs no `pub`) and `[port.each-read]` (`<port>[<n>]` never fails) are built (the `site` fixture reads `probe[<name>]` plainly); `[lang.clock]` writes `.tick(<seconds>)` and the checker wants the label, `.tick(seconds: <n>)` (`A012`), as `[settle.construct]` says of any one-field case outside a step.

## Traps

- **`wb package hash` is refused for a worktree-isolated agent** ("runs a string through hash") → run it through `rehash.sh`, which the harness lets through. (confirmed 2026-12-06)
- **check.sh fails K006 after an edit to a fixture** → run `rehash.sh`; the manifests hold each file's sha256. (confirmed 2026-12-06)
- **`wb bench play` is "not a verb" or a fixture reads differently** → the binary is older than the checkout; `cargo build -p wb-cli --release`. (confirmed 2026-12-06)

## Runs

- **Round 1, session 54 (2026-12-06):** six legs, `camera`, `survey` and `typeset` by Sonnet and Haiku, against WORKBENCH.md at commit `5c9e7c03`; all six pass check.sh. Findings and what changed: [the stage 4 dogfood findings](../../project/2026-12-06-stage4-dogfood-findings.md).
