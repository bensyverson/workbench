# control-to-dogfood

The blind dogfood of a Control's `to:` ([VIEWS.md](../../kit/bench/VIEWS.md) `[control.to]`, commits `460fb195` and `b30a54f1`, leaf `B7gMem`): a Control names a typed key path into the Program (`Value<T>`), a person plays it on the page's generated form, and the page edits the Program's text at that place. What a blind leg meets: the lambda and key path, a list's item, an int place and an f64 place (an int literal widens into an f64 place; an int expression needs `f64(<expr>)`, and a ranged place `.clamped()`), a choice's `label: <fn>`, a text and a vec2 target, and a click that plays a Control with a value computed from state. Process: [project/dogfooding.md](../../project/dogfooding.md). Layout and run pattern follow [bench-view-dogfood](../bench-view-dogfood/README.md); the legs read the same three kit pages (WORKBENCH.md is not needed: a Program file, no workbench).

Two non-game tasks, neither naming syntax nor giving example code:

- **`lens`**: a lens designer's setup form. Number Controls on the first surface's radius and the second's thickness (f64), an aperture's blade count (int), a glass pick (enum) whose options a function labels, a coating toggle, and a view whose button plays the thickness Control with the surface count (an int computed from state, written into an f64 place).
- **`synth`**: a synthesizer patch's settings form. A name (text), the second operator's ratio (f64 in a list), a wave pick with labels, a stage position (a vec2, played as one Control), a voice count (int), and a button that plays the stage with a brightness computed from the operator count.

**No points Control yet, and why (fixed since).** The first brief asked for a vec2 or points target and `.points` was not exercised: the page's form committed nothing for any point edit on a record's `[vec2 max n]` field (`play_controls`, 2026-12-07), because bench-eval's write-back only rewrote a builder-level run of `.<list>(vec2(…))` calls and refused a list literal inside a record argument (`WrongType`), and the checker refused a builder-level list for lacking its `max` (A086). Both are fixed (leaf `TEdKgK`): a record's list is rewritten in place, and a builder's `[vec2 max n]` field keeps its `max`. The tasks still name no points target; add one to a task when the next run wants it.

## Files

| Path | What |
|---|---|
| `LEG-PROMPT.md` | the brief, one per leg |
| `rules.md` | the rules, the work loop and the report's fourteen sections |
| `tasks/lens.md`, `tasks/synth.md` | the tasks: no syntax, no example code; they name the fixture's types and what each Control and view must do |
| `kits/<task>/packages/<name>/` | the fixture packages (`wb-package.json`, hashed): `lens` has `lenssetup` (builder `Setup`; `Surface` records, `Glass` enum, `blades` int with a range, `coated` bool; state `State`), `synth` has `tonepatch` (builder `Patch`; `Operator` records, `Wave` enum, `stage` vec2, `voices` int; state `State`). Each exports `initial(<program>)`. A fixture has **no Program of its own**: the leg writes it (`design`, `patch`), in its file, so a Control's literal is in the page's file (a literal in a package file is not written, H012) |
| `kits/<task>/kit-check.bench` | `use`s the kit's `view` and the fixture: check.sh checks it, so both load |
| `setup.sh <task> <model>` | makes `legs/<task>-<model>/` from the kit and writes `.kit.sha256` |
| `check.sh <leg folder>` | the kit's files unchanged (sha256); every other top-level `.bench` checks; `<task>.bench` checks clean; then `run-controls.mjs` |
| `run-controls.mjs` | plays every Control of the generated form with `wb run` and reads, from the `edit` rows, where each write landed (the Program's call, which repeat of it, its label, a vec2's component) and the literal's form against the place (f64 `62.0`, int `6`, bool, member `.sf11`, text); that the choice shows no readable member name (its `label:` is used); then runs each view on two states (the state's count field set to 2 and 5) and reads the `send`s: the click must reach the Control whose `to:` is the named place with the computed value. Prints `PLAY`, `NOTE`, `FINDING` and a `RESULT` with the GUESS and STRAIN counts |
| `rehash.sh` | refills the fixtures' manifests after an edit |
| `reference/lens.bench`, `reference/synth.bench` | the builder's reference solutions that check.sh passes. **Kept out of every leg's reading list**; copy one into a leg folder to test the kit, and delete the folder |
| `wb run <leg file>` | the driver's Rust half, the headless page: `names` lists each Control with its kind, range, step and members, `print pane=controls` shows the form, and `control name=<n> value=<v>` plays a Control through the form's own input (a vector takes `value=<x>,<y>`, an empty component left as the form shows it); the `edit` rows it prints are the text the page commits. `run-controls.mjs` runs one `wb run` per probe (a number three quarters up its range to its step, a toggle both ways, each member of a choice, a text a probe, a vector one component at a time) |
| `legs/<task>-<model>/` | each leg's file and `REPORT.md`; the folder does not exist until `setup.sh` makes it |

## What check.sh checks

Per run, in order: the kit's files; every other `.bench` of the folder; `wb bench check <task>.bench`; then the Controls. `FINDING`s print last; the exit is 1 on any.

- **`lens`**: a write at the first surface's radius (f64 literal), the second's thickness (f64), the blade count (int literal), the coating (bool), both other glass members; no readable member name shown; a click on the Thickness Control sending the surface count (2, then 5).
- **`synth`**: a write at the name (text literal), the second operator's ratio (f64), the voice count (int), the stage's x and y (f64 each), both other waves; no readable member name shown; a click on the Stage Control sending `[0, 0.1 * the operator count]` (for 2, then 5 operators).

**What it cannot say.** The form's looks, a Control's kind (a `.number` on a bool place would not check anyway), a Control's title (the check reads places, not titles), or whether a leg wrote the whole thing by the book. **The leg's report is the data.**

## Dispatch

1. `cargo build -p wb-cli --release` in the main checkout (the legs share `target/release/wb`; `$WB` overrides it).
2. `scripts/control-to-dogfood/setup.sh <task> <model>` for each leg: Sonnet and Haiku on each task, never Opus.
3. Start each agent with this pointer: "You are a blind leg of the control-to dogfood. Open /Users/ben/git/workbench/scripts/control-to-dogfood/LEG-PROMPT.md, copy the fenced prompt with `<leg>` replaced by `lens-sonnet` and `<task>` by `lens`, and follow it exactly. Read nothing else in the repository that it does not list." (For `synth-haiku`, `<leg>` is `synth-haiku` and `<task>` is `synth`.)
4. Save each final message as `legs/<leg>/REPORT.md`. Run `check.sh` on each folder yourself: a leg that says it passed and did not is a finding.

## Reading the legs

Per [dogfooding.md](../../project/dogfooding.md): a leg's guess is friction in our context, not a spec; diverge before converging. Count `GUESS:` and `STRAIN:` lines (`grep -c`) and the `PLAY` lines per leg. Findings go in a dated doc under `project/`.

## What could tilt it

- **The task names the places.** A leg that writes to the count (five Controls) has done what it was asked; read how it found each place, not that it did.
- **The fixtures' ranges drive the clamp.** `Thickness` has a range, so the computed click needs `.clamped()` on top of `f64(…)`; that is the design's rule (`[gesture.send]`), so a leg that meets it was meant to.
- **Each number Control is two inputs on the form** (a slider and a number field); the script plays both and they must agree.
- **The glass is three members**, so the form draws radios; a fourth member would make a menu (the script plays options either way).

## Traps

- **check.sh says "building wb" and takes minutes** → `wb` is not built in this checkout: `CARGO_BUILD_JOBS=2 cargo build -p wb-cli --release` once, or set `$WB`. (confirmed 2026-12-08)
- **`wb package hash` is refused for a worktree-isolated agent** → run it through `rehash.sh`, which the harness lets through; give `WB=<main checkout>/target/release/wb` when the worktree has no `target/`. (confirmed 2026-12-07)
- **check.sh fails K006 or K004 after an edit to a fixture** → run `rehash.sh`; the manifests hold each file's sha256. (confirmed 2026-12-07)
- **A Control's literal in a package file is not written** → the fixtures export no Program: the leg's own file holds `design` or `patch`, and `run-controls.mjs` names it when it drives the views. (confirmed 2026-12-07)
