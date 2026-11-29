# Draw-list paper trial

> **Frozen 2026-11-29** by [the view-is-the-web deletion plan](../../project/2026-11-29-view-is-the-web-deletion-plan.md): the kit's Draw lists, layers and canvas stage are being deleted, and this harness's subject is that path. Its records (`runs/`, `massaged/`) are untouched.
>
> - **Last commit at which its tests passed:** `de27674a564442762601535e0c4b15dead7d7158` (the whole suite green, 4,013 tests). To run it again: `git checkout de27674a564442762601535e0c4b15dead7d7158`, then `npm test` (or `node --test scripts/draw-trial/test`).
> - **Removed:** all of `test/` (35 tests): `accept.test.js` (1; the real kit's Draw build and `pageView`), `legs.test.js` (14; every case runs `check.js` on the real kit, which loads the Draw seam), `builders.test.js` (6), `ops.test.js` (8) and `render.test.js` (6). The last three test the checker's own emulation of draw lists and imported nothing of kit/draw; they were retired with the rest because nothing live depends on them and a half-frozen harness reads as a live one. The checker files (`checker/`, `check.js`) stay, untested.
> - `run.sh` and `docs/` are left as they were.

The dogfood trial of the ruled draw-list draft ([project/2026-11-26-draw-list-draft.md](../../project/2026-11-26-draw-list-draft.md), "Next"), before `Draw` is built (leaf `e3qYus`). A relay of three blind sessions: a **maze author** gives the maze package (entity-shaped) a `Draw` output built one op per item; a **particles author** gives particles (Canvas-shaped) one built with a pen; a **composer**, on their hand-ins, writes a **root package** whose `Draw` inputs take both pictures and whose `Draw` output layers them with a HUD, and a glue program that wires and shows it. The findings are in [project/2026-11-26-draw-list-trial-findings.md](../../project/2026-11-26-draw-list-trial-findings.md).

It is a **paper trial**: `Draw` does not exist in the kit, so the checker emulates it from the packet's `draw.md`, on the real kit for everything else. It reuses the seams relay harness ([scripts/seams-trial/](../seams-trial/README.md)): its run.sh guards, its placeholder `seams.md`, `runtime.md` and `packaging.md`, its package checks and G codes, its loader, D-pad and run helpers, and its `summary.js`.

## What is here

| Path | What |
|---|---|
| `docs/` | the trial's own packet, in placeholder style (names and numbers an author chooses are `<placeholder>`s with their rule; no worked example): `draw.md` (the `Draw<max>@frame` seam, the op table, `colors` and `images`, the three builders `from` / `each` + `from` / `pen` and `layers`, `Draw` inputs read through a whole-list builder's second parameter, conversion on the wire, renderers and profiles), `rules.md` (R1–R10, the W codes), `task-{maze,particles,compose}.md` |
| `brief.md`, `run.sh` | the brief and launcher: `run.sh maze\|particles <dir> <model>`, `run.sh compose <dir> <model> <maze-leg> <particles-leg>`. `<dir>` must be fresh, absolute, outside the repository and `~/.claude` (use `/private/tmp/e3qYus-<leg>`). It copies `draw.md`, `rules.md`, the role's task, seams-trial's placeholder `seams.md`, `runtime.md` and `packaging.md`, `check.sh` and `hash.sh`; an author gets the seams relay's reference hand-in (`scripts/seams-trial/fixtures/valid-2/<role>`, version 0.2.0, ports and runtime already there); a composer gets both authors' packages as they left them and `api.md` (kit/API.md) to write its root package with. No `reference.md`: kit/package's reference would print the stand-in ports |
| `check.js` | `node scripts/draw-trial/check.js <dir> --role maze\|particles\|compose`, with `DRAW_TRIAL_LOG` appending one JSON line per run. Exit 0 clean, 1 violations, 2 bad invocation, 3 the checker failed (the stack goes only to the log, so a blind leg sees no repository paths), 4 a folder is missing |
| `checker/define.js` | the `kit/define` a hand-in imports (the UI trial's stand-in, with Draw emulated): `defineDialect` takes each `Draw<max>@frame` port and the `colors` and `images` keys out into `draws`, and puts an Event port of `{ at: point2@<frame> }` in each Draw port's place. The real kit then accepts the Dialect, and kit/compose checks every Draw wire (S111, S112, S251, S301) and plans its frame edge, which the checker converts each op by; nothing ever pushes to those ports, so a run is unchanged. `defineRuntime` adds the stand-in ports' events maxes |
| `checker/hook.js` | resolves every `kit/define` import to `define.js`, registered after the UI trial's hook so it runs first |
| `checker/ops.js` | the op table typed (`typeOp`), `colors` and `images` checked, a color resolved to `#rrggbbaa`, an op converted by an edge (draw.md's column: positions by scale and offset, `size`, `r`, `width` by scale, `tiles` and `text` by `at` only), its box, and an op carried across a wire (colors resolved, images named `<part>.<image>`) |
| `checker/builders.js` | a Draw output's builders read into layers (W002), the static max of their source (an `each` list's max, a pen layer's `max`, an array literal's ops plus each spread input's max), the source scanned with kit/parse (subset codes; `map`, `flatMap`, `filter`, `forEach`, `reduce`, `push`, `concat` are W003; a free name that is not a parameter, a Dialect global other than `$` and the inputs, or a top-level helper or constant of the file is W003; a helper it calls is scanned too), and the builder run as plain JavaScript on one state |
| `checker/render.js` | the Canvas 2D stub (one call per op, counts, ops outside the stage) and the Game Boy profile (refuses `rect`, `ellipse`, `line`, images not in 8-by-8 cells or scaled, a third `tiles` layer, a stage over 160 by 144, more than 40 sprites or 10 on a row; colors to 4 shades by brightness), and the profile's composition-time refusal of a `Draw<max>` over 40 |
| `checker/legs.js` | **An author leg:** the seams relay's `checkLeg` (its G002–G004 dropped: the starting package already has them), W030 (minor below 3), the Dialect's Draw declarations (W001–W003, a static W005), then every example run headless (the maze steered to a coin) and the list built after every step: typed (W004), within its max (W005), not throwing (W006), showing the run (W010: the maze, an op over the player's cell; the particles, ops near the first five live particles), and the largest list drawn by both renderers (the Game Boy's with the frame's extent fit into 160 by 144). **The compose leg:** the one root folder beside `maze/` and `particles/`, kit/compose's check with the stand-in seams printed as `Draw<…>@<frame>`, the root's own declarations, the shown root (W020), the Draw wires (W021: both ends Draw, the output's max within the input's), both pictures wired into the root (W022); then the run, steering the maze to a coin: after each step each producer's list is built, carried and converted by its wire's edge into the root's inputs, and the root's builder runs on them; its list is typed and held to its max, must hold a text op (W023), both pictures (W022), and within half a second of the pickup a particles op within one converted cell of the coin, drawn after the maze's op there (W024); then the renderers on the largest shown list, and a replay |
| `fixtures/valid/` | the integrator's reference hand-ins, written from `docs/` (the dogfood): maze 0.3.0 with `view: Draw<8193>@cell` in three layers (`each: "walls"` rects, `each: "coins"` ellipses, the player as one whole-list op) and `walls` and `coins` added to the state; particles 0.3.0 with `view: Draw<10000>@px`, a one-line pen of ellipses; `arcade/`, a root package (`board`, `fx` Draw inputs, a `score` value input copied into the state by its runtime, `view: Draw<18194>@screen` as `[...i.board, ...i.fx, <text op>]`); and `workbench.js`. The leg folder for a compose check is `fixtures/valid/` itself |
| `test/` | `ops.test.js`, `builders.test.js`, `render.test.js` (units), `legs.test.js` (the reference hand-ins pass every leg; each of twelve broken copies gives its code) |
| `record.js` | `node scripts/draw-trial/record.js <leg-dir> <runs-dir>/<leg>`: copies a finished leg's package folders, `workbench.js`, `REPORT.md`, `log.jsonl` and its transcript, gzipped |
| `massaged/2026-11-26-compose/`, `test/accept.test.js` | the compose leg's hand-in massaged to the rulings, and its acceptance run on the real kit (below) |
| `runs/2026-11-26/{maze,particles,compose}/` | the three recorded legs: hand-in, `REPORT.md` (the leg's own), `REPLY.md` (its closing reply, saved by the integrator), checker log, gzipped transcript |

`fixtures/` and `runs/` import `kit/define` by its bare name, so they are excluded from `tsconfig.json` and kept out of `test/` ([the define-trial Traps](../define-trial/README.md#traps)).

## Running the trial

The maze and particles legs run in parallel, then the compose leg on their hand-ins:

```sh
scripts/draw-trial/run.sh maze /private/tmp/e3qYus-maze claude-sonnet-5-5
scripts/draw-trial/run.sh particles /private/tmp/e3qYus-particles claude-sonnet-5-5
scripts/draw-trial/run.sh compose /private/tmp/e3qYus-compose claude-sonnet-5-5 /private/tmp/e3qYus-maze /private/tmp/e3qYus-particles
node scripts/seams-trial/summary.js /private/tmp/e3qYus-maze /private/tmp/e3qYus-particles /private/tmp/e3qYus-compose
```

`run.sh` needs the sandbox off (`claude` reads `~/.claude`).

**Run 2026-11-26** (one relay, Sonnet 5.5 at every leg). The maze leg took 9 turns, 82 s and $0.34, and was clean at run 1. The particles leg took 9 turns, 62 s and $0.34, and was clean at run 1. The compose leg took 12 turns, 125 s and $0.56, and failed W024 three times. That was a checker defect: W024 converted the coin's cell by the maze's Draw wire edge, which starts from the frame the picture is drawn in. It is now fixed, with the recorded leg as its regression test. The composer's hand-in, unchanged, now checks clean, with a burst of 60 ops over the coin at (44, 68). The author legs' Game Boy note also now says that it fits the frame to the screen, which the maze leg had read as contradicting `draw.md`. The findings are linked above. Copy each leg to `runs/<date>/<leg>/` afterwards, and `diff -r` the composer's `maze/` and `particles/` against the authors' hand-ins (the checker trusts the hashes).

> **2026-11-26, after the run:** ruling 6 made an Event record global optional, so the recorded compose leg (`runs/2026-11-26/compose`), the reference hand-ins and their particles `examples/07.js` now guard `ev` with `if (ev != null)`, and the particles packages were rehashed. That one-line guard is the only change to the recorded hand-in; it keeps the W024 regression test running.

## The legs on the real kit (leaf `GCy994`, 2026-11-26)

The Draw build ([kit/draw](../../kit/draw/README.md)) replaces the checker's emulation for the acceptance run. `massaged/2026-11-26-compose/` is the recorded compose leg's hand-in (its `maze/`, `particles/`, `arcade/` and `workbench.js`, which hold the two author legs' hand-ins unchanged (until the tap latch below)), massaged to the rulings of 2026-11-26 (leaf `pSo5YA`), each manifest rehashed with `node scripts/pkg/hash.js <package>`. `test/accept.test.js` loads it with the seams relay's loader on the real kit (no Draw stand-in), checks and builds it, steers the maze onto a coin, and checks that the shown list holds the burst's ellipses over the maze with the HUD on top, that it draws on Canvas, and that the Game Boy profile refuses it by kind at composition (S401: `rect` from the root and the maze, `ellipse` from the maze and the particles) and at draw time (J042). These packages draw with rects and ellipses, so no leg fits the Game Boy; kit/draw's tests hold a Game Boy-shaped list that does.

**The massage, against `runs/2026-11-26/compose`** (`diff -r runs/2026-11-26/compose massaged/2026-11-26-compose`, ignoring the records and the three rehashed manifests): four source files.
- **arcade** (ruling 4): the view's builder reads the record and the inputs global, `(s, record) => [ … ...wired.board, ...wired.effects, … "SCORE " + wired.score … ]`, instead of a second parameter of Draw inputs and a state that mirrored them. Its state shrank from five fields to `{ t }`, its runtime from a copy of the inputs to a clock (6 changed lines in the Dialect, 4 in the runtime, 1 in its text view).
- **maze** (ruling 1): one added line, `max: (record) => 1 + record.grid.length * record.grid[0].length`, so its list's max follows the built grid under the `Draw<1025>` ceiling.
- **particles** (ruling 1): one added line, `max: (record) => record.maxParticles`.

The glue is unchanged. Builders, layers, colors and the op fields the packet chose needed no change, which is the finding: the rulings changed what a root writes, not what an author leg wrote.

> **Corrected 2026-11-28 (leaf `wRILOW`):** the host demo for this leg is `playable.js` beside it, the same composition plus the maze's pad wire, so the page has a D-pad; the glue below stays the hand-in and what the trial checkers read. See "The playable demo" below.

**Lowering the builders (leaf `vcIzt1`, 2026-11-26)** forced a second massage, of three Dialect files and one runtime (each manifest rehashed): every change is a builder reading something that was a JavaScript closure, or a string's length.
- **maze:** the floor layer read `s.grid[0].length`, which lowering refuses twice (a list index may be empty, L008; a string has no `length`, L002). The state gains `size: struct({ cols, rows })`, set once by the runtime's init (1 line), and the floor reads `s.size.cols` and `s.size.rows` (1 line). The builders read `CELL`, a top-level const of the file (L001), now also the Library constant `library: { CELL: { const: String(CELL) } }` (1 line). 3 lines in the Dialect and 1 in the runtime.
- **particles:** the pen called `tint` and `radius`, top-level helpers of the file (L001); they are now also Library functions, `library: { tint: { fn: String(tint) }, radius: { fn: String(radius) } }` (1 line).
- **arcade:** the view read `LINE`, a top-level const (L001), now `library: { LINE: { const: String(LINE) } }` (1 line).

Nothing in a builder's own text changed but the maze floor's one line: the op literals, the ternaries over two op kinds, the concatenation of two Draw inputs with a HUD, and the pen's `for…of` all lowered as written.

## Massage for declared Controls (2026-11-27, leaf `FhnOhO`)

[Declared Controls](../../project/2026-11-27-controls-draft.md) retired the kit's own pad (`PAGE_CONTROLS`), defineUI's `inputs` and `emits`, and the manifest's `elements`, and raised `KIT_VERSION` to 0.5. Every fixture and run record a test loads was massaged to the new API; run records no test loads stay as handed in. Sizes are `git diff --numstat` against `b115e90` (lines added / removed); a manifest's count includes its rehash (`node scripts/pkg/hash.js <dir>`).

| File | Size | What |
|---|---|---|
| `fixtures/valid/maze/maze.ui.js, massaged/2026-11-26-compose/maze/maze.ui.js` | +7 / −10 each | `inputs` replaced by the package's own `pad` Control (as the seams trial's maze) |
| `fixtures/valid/{maze,arcade}/wb-package.json, massaged/…/{maze,arcade}/wb-package.json` | +1–2 / −1–2 each | `"kit": "0.5"`, rehash |
| `fixtures/valid/particles/*, massaged/…/particles/*` | +1 / −1 (ui), +3 / −3 (manifest) | `emits` removed; `"kit": "0.5"`, `elements` renamed `modules` |
| `runs/2026-11-26/compose/maze/maze.ui.js` | +5 / −9 | a run record a test loads (W024): `inputs` replaced by a declared `pad` Control |
| `runs/2026-11-26/compose/{maze,particles,arcade}/wb-package.json` | +1–3 / −1–3 each | `"kit": "0.5"`, `elements` renamed `modules` (particles), rehash |
| `runs/2026-11-26/compose/particles/particles.ui.js` | +1 / −1 | `emits` removed |

## The playable demo (2026-11-28, leaf `wRILOW`)

The recorded glue's maze declares its `pad` Control but nothing wires it (S120), so `workbench.js` on the host page shows no D-pad and cannot be played. `massaged/2026-11-26-compose/playable.js` is a copy of that glue plus `page` from `kit/compose` and `.wire(page.out.pad, dungeon.in.pad)` (two lines); it is the host README's example, and `workbench.js` stays as the hand-in and what the trial checkers read. A host load test (`kit/page/host/test/load.test.js`) checks the demo has the `pad` Control and no S120.

The demo also needed its maze runtime to see a tap: at a 1/8 s tick, a press and its release can both land in one instant, and reading only the last pad record made the release win, so a quick key press or D-pad click did nothing. `maze/maze.runtime.js` now treats any direction true in an instant's pad records as held for that step, while the pad it carries forward is still the last record, so a tap moves once and does not stick (manifest rehashed). A test in `test/accept.test.js` pins it.
