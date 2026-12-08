# Guide trial, arm A: findings (2026-12-08)

Arm A of the guide trial: each leg was told only "Make a <thing> using bensyverson/wb", got the assembled `wb` tree at `0.1.0+19c4ba5f`, and read the guide before writing anything. Twelve legs: Haiku, Sonnet, DeepSeek v4.1 (OpenCode) and Qwen4 (pi) on `drums`, `epidemic` and `pendulum`. Legs and reports: `~/wb-trials/2026-12-08/<task>-<model>/`; numbers from `scripts/guide-trial/check.sh <leg>` and `scripts/guide-trial/tally.sh ~/wb-trials/2026-12-08`. Read as design research ([dogfooding](dogfooding.md)): a leg's guess is friction in our context, not a spec.

## Numbers

| Model | drums | epidemic | pendulum | Wall (s) | Difficulty | GUESS lines |
|---|---|---|---|---|---|---|
| Sonnet | 5/5 | 6/6 | 5/5 | 99 to 177 | 2 | 8 to 9 |
| Haiku | 5/5 | 0/2 | 5/5 | 159 to 229 | 3 | 10 to 11 |
| DeepSeek | 5/5 | 6/6 | 5/5 | 533 to 1,055 | 3 | 12 to 15 |
| Qwen4 | 5/5 | 4/5 | 5/5 | 199 to 350 | 3 | 14 to 18 |

Every leg but one delivered a page that checks and loads clean. The two misses:
- **epidemic-haiku** never ran `wb` after its first compound shell line was refused by the trial's `dontAsk` allowlist (it refuses `a && b` unless every part is listed, and refuses `for`, `;` and redirects). It wrote the package by hand and left the manifest's `files` empty (K004). **The harness sank this leg, not only the guide.** Sonnet met 4 to 12 refusals per leg and worked around them.
- **epidemic-qwen**'s one fail is WB007, a panel overflowing its cell. Ben ruled (2026-12-08) that layout findings are information, not defects, so it counts as built.

The check is a floor: it plays nothing, drags nothing, and does not judge the look. No leg could open its page in a browser, so every runtime claim in the reports (a drag, a held pad, the sound) is the leg's belief.

## What every model hit

Ranked by how many legs named it. Each is a guide fix unless marked.

1. **Install points at a source build** (11 of 12). `places/shell.md` says clone and `cargo build`; the legs had a `wb` on PATH and a shipped `bin/core.wasm`, which no page names, and the guide calls the core `wb_wasm.wasm` in one place and `<core.wasm>` in another. Partly a trial artifact (the wrapper), but a release reader will meet the same "is it already installed?" question. Fix: "if `wb` is on PATH, skip this"; one name for the core. The real fix is `anSWom` (wb embeds its core, so `bundle` takes no `--wasm`).
2. **No plot recipe** (all four epidemic legs). The only chart in the guide is the skeleton's bar chart, which is about handles. Every leg assembled a line plot from `[attr.table]` and `polyline`/`points` by hand. Fix: a `plot` recipe (a series over time in a frame, with an axis label).
3. **The Color story** (5 legs). Which `Color` cases exist (`starter.bench` uses `.shade`, which an HTML attribute refuses), that `Color`, `hex` and `Anchor` must be imported from `"view"` (no example imports them), and that panels take a bare `Ink` name while markup takes `.ink(of: …)`. Fix in views-and-controls.md and drawing.md.
4. **A Control on an event input: the record's shape and `shows:`** (4 legs). The topic page never says the record carries `value`, nor that `shows:` keeps a slider over an event input in step with the state. Fix: one snippet in views-and-controls.md.
5. **No held pad** (3 of 4 drums legs). audio.md still says "if `reference/VIEWS.md` has `[gesture.hold]`", from before the hold gesture landed (16aa21ea). Fix: a `pad` recipe pairing `.triggers` with `on: hold(…)` and `data-held` styling.
6. **Testing a workbench driven only by `to:` sliders** (3 epidemic legs). The guide's "done when: a play with a log shows the task working" cannot be met: a log has no entry for a Program edit. Legs played scratch copies with other literals. **A design gap, not a doc gap**: filed against `QhbqGq` (`wb run`), whose commands should include an edit. The guide says what to do meanwhile.
7. **A drag into a running simulation** (3 pendulum legs). The `drag` recipe and drawing.md teach grips, and a grip rebuilds the run at each move, which restarts the swing. The right tool, a `drag:` record into `step` (`[drag.record]`), has no recipe and its `DragPhase` is never declared on a page. Sonnet worked around it with a timed hold; DeepSeek found `[drag.record]`. Fix: a recipe "drag to set, release to run" with the drag record.
8. **A button that changes the run** (3 legs). Actions are "not built"; the route that works (`.record()` Control plus `el(.button, on: send(…))`) is only inferable. A union input on `.record()` is refused with an A085 that blames the name, not the type. Fix: a `button` recipe; the A085 message is an issue.
9. **`int` is 32 bits** (2 drums legs, one runtime trap). Nowhere stated. Fix: one line in start.md's crash course.
10. **Noise** (2 drums legs). Every drum or synth needs it; there is no recipe, and both legs hand-rolled an LCG. Fix: a noise recipe in audio.md.
11. **Log details** (4 legs): `T` is a rational string (`"1/4"`), an enum value is a string, an empty record is `{}`, a log's `"program"` field clashes with `--program`. Fix in testing.md.
12. **Reference noise** (3 legs): "Calls for Ben", leaf ids, design links, retired codes and history inside reference rules. They cost a reader each grep. Not a guide fix: the reference files are the kit's own binding docs. Filed.
13. **Links out of the checkout** (2 legs): `start.md` sends rule ids to `bensyverson/workbench: kit/bench/`. Same family as `8PvqKb`.

## Checker and CLI findings

Each is an issue under `16Hu0V`, one per defect:
- `E008` (a line cannot start with `+`): a continued expression is the first thing a physics author writes; the tip should show the fix (end the line with the operator). Also add it to start.md's first ten.
- A parse error in a package file makes the Program's builder steps read as undeclared (`A063`, "No name of this kind is declared yet"): a cascade.
- Diagnostics print a file's base name only: a Program and a package both named `pendulum.bench` are indistinguishable.
- `grow(label: &x)` gives `E001 Unexpected '&'` with a tip that points nowhere near the label.
- `wb preview` prints internal gesture names (`case1("cell", …)`), prints `data-hold=""` on every hold element of a static sample, and prints every view's whole SVG (131 KB in one leg) with no summary.
- A bundled page's `<title>` is always `Bench`; nothing sets it.
- `[settle.kit-types]` lists `union Clock { tick, frame, demand }` without `.audio`.
- **The manifest hash** (epidemic-haiku): a package is unusable until `wb package hash` fills its `files`, and nothing tells a reader the hash cannot be written by hand. Weigh letting `wb bench check` accept or fill an unhashed package while it is being authored.

Already filed and confirmed by a leg: `fVLRCw` (A034's tip), `tgRyi4` (A002 for an exported type), `8PvqKb` (kit paths in messages).

## Design questions raised

- **A framed view is stretched to its box**, so a physical drawing shears when the pane is not square; there is no uniform fit and a view cannot read its box. (pendulum-deepseek.) Filed as an issue; it decides whether a `fit:` belongs on a framed view.
- **Cap and Join have no member list** on any page (pendulum-qwen): a reference gap.

## What worked

The check, play, preview, bundle loop; the checker's tips (Sonnet: "fixed every error in one round"); `wb preview`'s panel-fit findings ("better than the docs"); audio.md's advice to keep a peak in the state and print it, which is how three legs proved their machine makes sound.

## What changes before the next run

1. The guide fixes above (items 1 to 11, 13).
2. **The Claude legs run in Claude Code's OS sandbox** instead of the `dontAsk` allowlist, so a compound shell line is not refused and the run measures the guide, not the harness.
3. Arm A is rerun on the fixed guide beside arm B (dream code first, `NN5lWK`), so both arms read the same guide.
