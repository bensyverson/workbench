# bench-wb-dogfood

The stage 4 dogfood (leaf `7EzfFN`): blind legs write a workbench file in Bench, putting two or three packages together as [WORKBENCH.md](../../kit/bench/WORKBENCH.md) says, against fixture packages that have the port surfaces of the gallery's. Three tasks: the designed camera (`camera`: a lens design and a scene, two edges, a delayed focus request), the survey (`survey`: a site, a rover and a tally, a port per declared name, a renamed field, 2-D frames placed by offsets) and a typeface with two proof sheets (`typeset`, the non-game task). Process: [project/dogfooding.md](../../project/dogfooding.md). Built by the same plan as [bench-pkg-dogfood](../bench-pkg-dogfood/README.md), the stage 2 dogfood.

**The kit does not check a workbench file yet** (the Workbench builder's handles are a later leaf; WORKBENCH.md, "What does not check yet"). So `check.sh` cannot say a leg's workbench is right; the leg's **report is the data**, and the real check will later be compared with the legs' predictions (report section 13).

**A departure from the leaf's text.** The leaf says a leg reads `kit/START.md` and `kit/API.md`. Those describe the retired JavaScript kit (a `workbench("x").part(...).wire(...)` call chain and `export default`), which would teach the wrong thing. A leg here reads `LANGUAGE.md`, `MODULES.md` and `WORKBENCH.md` in `kit/bench/` instead, with `rules.md`, its task and its folder.

## Files

| Path | What |
|---|---|
| `LEG-PROMPT.md` | the brief, one per leg |
| `rules.md` | the rules, the work loop and the report's thirteen sections (the stage 2 twelve, with the stage 4 ones in place, and a rule-by-rule section on WORKBENCH.md) |
| `tasks/camera.md`, `tasks/survey.md`, `tasks/typeset.md` | the tasks; each says what to compose in the gallery's terms and each port's intended frame in a table, with no syntax |
| `kits/<task>/packages/<name>/` | the fixture packages, real manifest packages (`wb-package.json`, hashed): `camera` has `lensbench` and `scene`; `survey` has `site`, `rover` and `tally`; `typeset` has `grotesk` and `setter`. Each is a language (builder, records, `language` block with `clock`, `init`, `step` and `text`) with the gallery package's port surface and a stand-in body; each file's head comment says its frames. Ports are written untagged |
| `kits/<task>/kit-check.bench` | `use`s every package of the kit and the kit's two: check.sh checks it, so the fixtures are proved to load |
| `setup.sh <task> <model>` | makes `legs/<task>-<model>/` from the kit, adds copies of `kit/bench/packages/workbench` and `units` (a `use "workbench"` is found as a folder until built-in resolution lands), and writes `.kit.sha256` |
| `check.sh <leg folder>` | the kit's files unchanged (sha256); every other top-level `.bench` checks; the workbench file `<task>.bench` exists, **parses** and holds a `pub let <name> = Workbench()`; prints the checker's other findings on it without counting them |
| `rehash.sh` | refills the fixtures' manifests after an edit (`wb package hash` on each) |
| `legs/<task>-<model>/` | each leg's file and `REPORT.md` (the final message, saved by the main thread); the folder does not exist until `setup.sh` makes it |

## What check.sh checks, and what it cannot

Parse errors are separable from check errors: a finding whose code starts with `E` is a parse error (`E001`, `E005`), `K` is a package that did not load (a stale hash, a missing package), and `A` is a checker finding. A file that does not parse reports only its `E` findings (the checker stops there). So check.sh fails on `E`, `K` and a missing `Workbench()` chain, and **prints but does not count the `A` findings**, split in two groups. **STAND-IN NOISE** is what the handle stand-ins always give until the handles leaf lands, told by code and the handle shapes: `A033` "has no member `in`/`out`/`frame`" (a handle path), `A007` "Expected `int`, found `<Type>`" on a line holding `.part(` (the stand-in `Part` record's one field), and `A007` where a type naming `Cell` or `Sink` is expected (a part or a slider written bare). **OTHER FINDINGS** is everything else: a real mistake in a leg's part `let`s, a param's type, a constant with no type, printed with its tip and a note when the checker offers an edit. In round 1 every leg met the noise unlabeled (13 to 20 findings a run) and all six named it as misleading in their reports; the split came after it (session 54). A leg that passes has written a file that parses. Nothing more.

An empty workbench file (only `bench 1`) parses and fails for having no `Workbench()` chain; a zero-byte or truncated one fails with its `E` finding; a missing one fails by name. Verified 2026-12-06.

## Dispatch

1. `cargo build -p wb-cli --release` in the main checkout (the legs share `target/release/wb`; an older binary lacks verbs and some checks the fixtures need, so rebuild first).
2. `scripts/bench-wb-dogfood/setup.sh <task> <model>` for each leg: Sonnet and Haiku on each task, never Opus.
3. Start each agent with this pointer: "You are a blind leg of the stage 4 dogfood. Open /Users/ben/git/workbench/scripts/bench-wb-dogfood/LEG-PROMPT.md, copy the fenced prompt with `<leg>` replaced by `camera-sonnet` and `<task>` by `camera`, and follow it exactly. Read nothing else in the repository that it does not list."
4. Save each final message as `legs/<leg>/REPORT.md`. Run `check.sh` on each folder yourself: a leg that says it passed and did not is a finding.

## Reading the legs

Per [dogfooding.md](../../project/dogfooding.md): a leg's guess is friction in our context, not a spec; diverge before converging. Count `GUESS:` and `STRAIN:` lines (`grep -c`). Compare each leg's section 13 predictions with what the real check says once the handles leaf lands. Findings go in a dated doc under `project/`.

## What could tilt it

- **Nothing judges the workbench file.** A leg that writes a wire the exact-fit rule refuses (`[wb.wire-fit]`), a loop with no delay or an edge between the wrong frames passes `check.sh`. Read the file against the task by hand.
- **The tasks name each port's frame in a table**, so a leg can reason about `.edge` without tags; a leg that gets an edge's direction or scale wrong is a finding on `[wb.edge]`, and the table is the one place a task states what the checker will later derive from tags.
- **The fixtures make some answers easy to copy.** The camera's `focusAt.to` against the scene's `focusRequest.distance` forces a `.rename` and a loop; the survey's tally takes `at` so the exact fit holds; the two sheets read one slider. A leg that does these things did them from WORKBENCH.md, but the shapes were chosen to need them.
- **The camera's frames are only half meters.** The scene's `lens` input is millimeters in `focal` and `sensor` and meters in `focus` (as the gallery's), not meters throughout.
- **Known mismatches a leg will hit, from the checker at commit `515ac22e`** (each is a finding for the main thread, not a leg mistake; check.sh prints them as `A` findings):
  - `[wb.part-let]` says a part `let` may be `pub` or not; the checker refuses a non-`pub` part `let` that declares names (`.probe(<name>)` on the survey's site) with `A065`, which since session 54 offers the `pub` edit (WORKBENCH.md "What does not check yet").
  - `[port.each-read]` says `<port>[<n>]` gives a `<T>` for `[<Name>: <T>]` and a `<T>?` for `[<Name>: <T>?]`; the checker gives `<T>?` for the first (`A048` on use) and refuses the read of the second (`A016`). The `site` fixture reads `probe[<name>] ?? <fallback>` on the plain form so it checks.
  - `[lang.clock]` writes `.tick(<seconds>)`; the checker wants the label, `.tick(seconds: <n>)` (`A012`), as `[settle.construct]` says of any one-field case outside a step.

## Traps

- **`wb package hash` is refused for a worktree-isolated agent** ("runs a string through hash") → run it through `rehash.sh`, which the harness lets through. (confirmed 2026-12-06)
- **check.sh fails K006 after an edit to a fixture** → run `rehash.sh`; the manifests hold each file's sha256. (confirmed 2026-12-06)
- **`wb bench play` is "not a verb" or a fixture reads differently** → the binary is older than the checkout; `cargo build -p wb-cli --release`. (confirmed 2026-12-06)

## Runs

- **Round 1, session 54 (2026-12-06):** six legs, `camera`, `survey` and `typeset` by Sonnet and Haiku, against WORKBENCH.md at commit `5c9e7c03`; all six pass check.sh. Findings and what changed: [the stage 4 dogfood findings](../../project/2026-12-06-stage4-dogfood-findings.md).
