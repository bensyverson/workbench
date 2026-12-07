# bench-page-dogfood

The dogfood of the actions and audio-out drafts (leaf `vPgkcr`): blind legs write an **action** (a button of a package's `ui` block that makes a file or an edit to the Program's text, [VIEWS.md](../../kit/bench/VIEWS.md) "Actions (draft)") or an **audio voice** (a part that fills blocks of samples a page plays, [MODULES.md](../../kit/bench/MODULES.md) "Audio out (draft)" and [WORKBENCH.md](../../kit/bench/WORKBENCH.md) `[wb.audio]`). Three tasks, two of them not games: **Lens Bench's prescription as CSV** and a tidy-up as one undoable edit (`lens`), **the PEG playground's parse tree as a file**, in slices with progress and Cancel, and a subtree in one call (`peg`), and **an FM voice bank** with a key input, four voices, a meter output and a stereo or mono block (`fm`). Process: [project/dogfooding.md](../../project/dogfooding.md). Built after [bench-view-dogfood](../bench-view-dogfood/README.md) and [bench-wb-dogfood](../bench-wb-dogfood/README.md), whose layout it follows.

**A departure from the leaf's text.** The leaf says a leg reads `kit/START.md` and `kit/API.md`. They teach the retired JavaScript kit and are not given: a leg reads `README.md`, `LANGUAGE.md`, `MODULES.md`, `VIEWS.md` and `WORKBENCH.md` of `kit/bench/`, with `rules.md`, its task and its folder.

**Nothing in the drafts parses yet**, so this kit cannot run a leg's action or step. `check.sh` runs `wb bench check` and **sorts the findings** (`classify.mjs`): EXPECTED are exactly the unbuilt names (A084 for the `action` entry; A005 for `Gives`, `Step`, `edit` of `view`; A002 for `Mono`, `Stereo`, `Gives`, `Step`, `Edit`; A033 for `Clock` with no case `audio`), PROBABLE FALLOUT is any other finding on a line that uses one of those names, and REAL is the rest and fails the run. It also looks in the text for what the task asks (the entries, the work record, `.more` and `.finished`, the audio clock, an `inout Mono` or `inout Stereo` parameter, a write by index, a key input): the shape, never the behavior. **The leg's report is the data**; its fourteenth section predicts what the built checker will say, to be compared once the actions leaf (`XbeuRt`) and the audio leaf (`hWZ0LG`) land.

## Files

| Path | What |
|---|---|
| `LEG-PROMPT.md` | the brief, one fenced block; `setup.sh` fills it for a leg and writes `legs/<leg>.prompt.md` |
| `rules.md` | the rules, the work loop, the expected refusals and the report's fourteen sections |
| `tasks/lens.md`, `tasks/peg.md`, `tasks/fm.md` | the tasks, in words with no syntax and no example code |
| `kits/fm/kit-check.bench` | the one kit file of `fm`, which has no fixture. `lens` and `peg` take **the stage 3 kits' fixtures**, `../bench-view-dogfood/kits/<task>/` (packages `lensbench` and `langplay`, with their manifests): one copy, and its `rehash.sh` refills them |
| `setup.sh <lens \| peg \| fm> <model>` | makes `legs/<task>-<model>/` from the kit, writes `.kit.sha256` and `legs/<task>-<model>.prompt.md` |
| `check.sh <leg folder>` | the kit's files unchanged (sha256); every other top-level `.bench` (not `scratch-*`) checks; `<task>.bench` is classified and held to the task's shapes |
| `classify.mjs` | the sorting and the task's shapes, called by `check.sh` |
| `legs/<task>-<model>/`, `legs/<task>-<model>.prompt.md` | each leg's file and `REPORT.md` (the final message, saved by the main thread), and the brief; neither exists until `setup.sh` makes it |

## Dispatch

1. Build `wb` once: `cargo build -p wb-cli --release` in the main checkout (the legs share `target/release/wb`; `$WB` overrides it; `check.sh` falls back to `target/debug/wb`).
2. `scripts/bench-page-dogfood/setup.sh <task> <model>` for each leg (it takes well under a second): Sonnet and Haiku on each task, never Opus. For example `setup.sh lens sonnet` makes `legs/lens-sonnet/` and `legs/lens-sonnet.prompt.md`.
3. Start each agent with the text of that `.prompt.md` as its whole brief. It names its folder, its task file and `check.sh`; the leg reads nothing else it does not list.
4. Save each final message as `legs/<leg>/REPORT.md`. Run `check.sh` on each folder yourself: a leg that says it passed and did not is a finding. Keep the best leg of each task for the findings under `kept/` (make it), as the other kits do.

## Reading the legs

Per [dogfooding.md](../../project/dogfooding.md): a leg's guess is friction in our context, not a spec; diverge before converging. Count `GUESS:` and `STRAIN:` lines (`grep -c`). Compare each leg's section 14 predictions with what the built checker and run say. Findings go in a dated doc under `project/`, which changes the drafts, not the legs.

## What could tilt it

- **A passing script says almost nothing.** The checker drops an `action` entry whole (A084), so an action's body is not checked, and an unbuilt output type makes the lines that use it fail by fallout. A leg that keeps its logic in plain `fn`s gets those checked; read the file against the task by hand.
- **The checker reports the first A084 only** (a stub with two actions printed one), so the count of EXPECTED findings is not the count of actions: the script counts the entries from the text.
- **The fixtures are the stage 3 stand-ins** (a thin-lens sum, a number parser), whose state has the gallery's shape. The tasks name what a leg needs from them in words; the PEG tree is recursive and the work record must hold a place in it, which the task forces by asking for slices.
- **The `fm` leg writes a whole package** and has no fixture to copy a shape from, so what it does is what the audio draft alone teaches. The `[wb.audio]` line is asked for in its report, because a workbench file needs a package folder the leg cannot make.
- **The draft's snippets use `<placeholder>` names**, and the tasks name nothing in the draft's words; a leg that copies a placeholder is a finding on the page.

## Traps

- **`check.sh` says "building wb"** → there is no `target/release/wb`; build it in the main checkout, or set `WB`. In a worktree, `CARGO_BUILD_JOBS=8 cargo build -p wb-cli --bin wb` makes `target/debug/wb`, which `check.sh` then finds. (confirmed 2026-12-07)
- **The filled `.prompt.md` names the main checkout's paths** (`/Users/ben/git/workbench/…`) → set a leg up in the main checkout after this kit is merged; in a worktree the paths the brief names do not exist. (confirmed 2026-12-07)

## Runs

- **Kit proof, 2026-12-07 (debug `wb`, worktree of commit `fc362ac1`):** an empty folder fails on the missing file; `lens.bench` with only `bench 1` fails with the four missing shapes; a stub with two actions, the draft names and a plain `fn` passes with 4 EXPECTED; the same with a type error (`"n" + 1`) in the plain `fn` exits 1 with 1 REAL; a stub that writes `out.samples[i]` into an unbuilt `Mono` reports the assignment (A026) as PROBABLE FALLOUT.
- **Legs, 2026-12-07 (batch with gpu-dogfood; findings in [the findings doc](../../project/2026-12-07-actions-audio-gpu-dogfood-findings.md)):** `lens-sonnet`, `peg-sonnet`, `fm-sonnet` and `fm-haiku` all passed `check.sh` (1, 4, 4 and 1 runs; GUESS 2, 3, 1, 2; STRAIN 1, 2, 0, 1; difficulty 2 each). The sorting hid one real error (`=> return` in an action's match arm, found only in a scratch copy), since an action's body is never checked. `fm-haiku` was not blind (it saw the parent session's context). Kept: `kept/lens/`, `kept/peg/`, `kept/fm/` (the Sonnet legs, each with its report).
