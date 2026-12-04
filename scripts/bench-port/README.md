# Bench port trial: rewrite real computation in Bench

The harness for steps 1 and 2 of [the pressure test plan](../../project/2026-12-03-bench-port-pressure-test-plan.md) (leaf `i0KTnc`): a fresh `claude -p` agent, given the kit's documents, a task, rules and a checker, rewrites a package's JavaScript computation in Bench, and a program judges the result against that JavaScript. Four tasks:

- **lens**: `examples/gallery/lens-bench/lensbench/optics/` (geometry, paraxial, trace and setup first; spots and fans after), 23 entries.
- **scene**: `examples/gallery/designed-camera/scene/optics.js` (the camera and its renderer), 7 entries.
- **synth**: `examples/gallery/fm-synth/fm/` (pitch, envelopes, the operator graph, the voices and the renderer, the `.wav` writer: per-sample state and speed), 19 entries, 4 with no declared signature.
- **grotesk**: `examples/gallery/grotesk/grotesk/` (outline construction: contours as nested lists, SVG path data as strings; primitives first, the lowercase, marks, custom glyphs and face build after), 17 entries.

No synth or grotesk leg has run yet. The integrator runs the legs and writes the findings.

## Run a leg

```sh
scripts/bench-port/run.sh lens /private/tmp/i0KTnc-lens-sonnet sonnet
BENCH_PORT_BUDGET=10 scripts/bench-port/run.sh scene /private/tmp/i0KTnc-scene-haiku haiku
BENCH_PORT_SETUP_ONLY=1 scripts/bench-port/run.sh lens /private/tmp/i0KTnc-look sonnet   # lays the folder out, starts no agent
scripts/bench-port/run.sh synth /private/tmp/7jbTk1-synth-sonnet sonnet
```

`<dir>` must be fresh, absolute and outside the repository and `~/.claude`; the sandbox off. Dogfood tiers: Sonnet and at least one Haiku, never Opus. `run.sh` writes `transcript.jsonl`, `stderr.txt`, `log.jsonl` (one line per checker run) and `wall.txt`; `scripts/lens-trial/metrics.js <dir>` reads a transcript's metrics.

## Check a folder

```sh
node scripts/bench-port/check.js <lens|scene|synth|grotesk> <dir> [<entry> …]
```

Exit 0 clean, 1 something fails, 2 bad invocation, 3 the checker failed, 4 no folder. `BENCH_PORT_LOG=<file>` appends a JSON line; `BENCH_PORT_SCALE=<0..1>` runs that fraction of the inputs (the line says which); `BENCH_PORT_TIMING=0` leaves out the timing. A folder holds `bench/<file>.js`, an optional `proposals.js` and `REPORT.md`.

Each entry is **PASS** (with its tier and, in the CPU tier, each need with the leg's file and line, and why a Bench slot refused it), **REFUSED** (the kit's own codes at the leg's line), **WRONG** or **NEAR** (differs from the original by more than 1e-9; NEAR is at most 1e-4), **TRAP** (a run-time budget), **THREW**, **VERIFIER REFUSES** (it lowered, but `kit/ir`'s `verify` refuses the Kernel of the entry or a helper: a kit bug, never a pass), **NO DECLARED SIGNATURE** (below), **BACKENDS DISAGREE** (interpreter against emitted JavaScript, compared exactly: a kit bug), **KIT CRASH** or **MISSING**. The last line counts n of m entries, by tier and by group. The entries that pass are then lowered **together**, as one library would be. A Bench entry also gets what kit/lir would refuse for GLSL, as written and with its signature's f64 made f32. A proposed signature is judged apart and never counted as a pass of the declared one. Every declared signature is judged first; `proposals.js` and its adapters then run in a worker thread ([`checker/proposed.js`](checker/proposed.js)), so nothing they patch reaches the declared verdicts and a `process.exit` in them is a BP120.

**An entry with no declared signature** is an `OpenSignature` (`{ group, from, open: "<why>", note }`, no `params` or `returns`): the kit's types cannot say the original's shape. The note gives that shape and what the adapters must give back; a leg proposes a signature. The last line counts these apart ("k entries have no declared signature, and j pass under a proposal"), and the exit is clean only when each passes under one. It is never part of the "together" line.

## Timing

For each passing entry (declared, or proposed), the checker times the emitted JavaScript against the original function on the same inputs and prints both per call, their ratio, how far the middle half of the samples spread, and the interpreter's time on the checked inputs ([`checker/timing.js`](checker/timing.js)): warm-up, then the median of 7 samples of at least 10 ms, the two sides taking turns. It never passes or fails anything. An entry's spec may give `timing` (its own larger inputs, another function to time against, `fresh` arguments for an original that changes them) and `limit`, one input of the size the original is really run on, run once: whether the rewrite's budgets allow it, and the steps and list items counted.

Read the figures with these in mind: a call under about a microsecond is mostly the timing loop's own overhead on both sides; the emitted CPU tier counts its budgets as it runs; the original is the oracle (shaped to the signature) unless the spec names another. `pixelLevels` and `buildFace` have no fair original, so only the emitted time is printed.

## How a library lowers on today's kit

Package library files and runtimes in Bench are not built ([the CPU tier draft](../../project/2026-11-27-cpu-tier-draft.md), stages 4 and 5). No kit change was needed to test the language: the harness declares a Dialect ([`checker/dialect.js`](checker/dialect.js)) with one slot per entry, typed by `tasks/<task>/signatures.js`, and calls `kit/lower`'s `lowerProgram` with a one-line lambda per entry, `(<args>) => <entry>(<args>)`, and the leg's top-level functions and constants as the program's helpers. The kit infers every helper's types from its call sites, and the Kernels run in `kit/interp` and `kit/emit/js`.

**What the wrapper hides**, so a finding is not read as more than it is:

- **Modules.** Imports are checked and then erased: all files are one namespace (BP104), so two files cannot each have a private `<name>`. The leg's text is parsed, never run.
- **The package.** No manifest, content key, `ctx.lib`, per-package signatures or budgets: stage 4 has to design all of that. Nothing here shows how a runtime or another package would call the library.
- **The declared environment.** The harness gives all of `Math` but `random`, `Number.isFinite`, `isInteger`, `isNaN`, `Infinity` and `NaN`. A real Dialect declares each member itself; a leg never meets that.
- **Entry types are given.** In a real library a function's types come only from its callers; here the signature types it.
- **One entry at a time.** A helper two entries call at two types passes each alone; only the "together" line shows it (L014, or L019 for a CPU helper a Bench entry shares).
- **Tier is chosen for the leg**: Bench first, then a CPU slot.
- **Signatures the harness already bent**, so a leg never meets these walls: `setup` returns a stop opening and no function field (`fieldConfig` replaces `cfg`); `geometryProblems` and `buildSystem` return records in place of English (the originals format with `toFixed`, which `f64` lacks: L002); the catalog is a list, not an object keyed by code; `camera`'s two functions are the entries `blurAt` and `limits`; `pixelLevels` is an entry the original lacks; `spots` and `fans` entries take setup's inputs, not its result. `parseCatalog`, `codeIndex`, `optimize.js`, `diagram.js` and `textPicture` are left out.
- **The grotesk signatures are not bent**; what they choose: list maxima (64 nodes a contour, 64 contours), a `[x, y]` pair as `list("f64", 2)`, a custom glyph's call arguments as one struct with optional keys (a union by slot was passed over). `path` (a builder object), `LOWER` and `MARKS` (dictionaries of functions) have no declared signature. Left out: `UPPER` and `DIGITS` (taken as empty, so the face is .notdef, the space, the lowercase, the marks and the customs' own characters), `rect`, `diag` and the parts as entries, `shape` (not exported), `paramValues`, `layout.js` and `files.js`. `fromPathData` is given only strings `pathData` writes.
- **Inputs are the checker's** (seeded, from the examples, perturbations and made-up stacks). A pass is agreement on them, not a proof.

### Measured speed (2026-12-03, a Mac with a load average of 17 to 26; times move with load, ratios less)

`node scripts/bench-port/check.js lens scripts/bench-port/fixtures/lens-ref indices sag firstOrder traceRay atPlane`, then the same for `scene scripts/bench-port/fixtures/scene-ref` and `synth scripts/bench-port/fixtures/synth-ref`. Emitted JavaScript against the original, per call:

| Entry | Input | Original | Emitted | Ratio |
|---|---|---|---|---|
| lens `indices`, `sag`, `atPlane` | 32 inputs | 11 to 14 ns | 12 to 14 ns | 1.0 to 1.1 |
| lens `firstOrder` | 32 inputs | 0.26 µs | 0.25 µs | 1.0 |
| scene `depthAt` | 32 inputs | 0.14 µs | 0.15 µs | 1.1 |
| scene `pixelLevels` | one pixel | none | 8.1 µs | |
| scene `photograph` | a 64 by 48 frame | 12.2 ms | 16.5 ms | 1.35 |
| synth `renderPatch` | epiano's phrase, 3.5 s at 44,100 Hz | 22 to 28 ms | 35 to 48 ms | 1.6 to 1.7 |
| synth `renderAll` | the same | 16 to 21 ms | 36 to 37 ms | 1.7 to 2.4 |
| synth `shape` | 100,000 points | 0.24 ms | 1.05 ms | 4.4 |
| synth `encodeWav` | 3 s, 16 bits | 0.61 to 0.67 ms | 4.2 to 4.4 ms | 6.7 |
| synth `base64` | that file | 2.2 ms | 2.3 ms | 1.0 |
| synth `exportWav` (proposed) | the epiano preset | 19 to 20 ms | 41 to 42 ms | 2.0 to 2.1 |
| grotesk `pathData`, `fromPathData` (proposed) | 32 inputs | 1.8 µs, 3.5 µs | 2.6 µs, 5.5 µs | 1.5, 1.6 |
| grotesk `bounds`, `shift`, `shear`, `rot180` | 32 inputs | 0.5 to 1.6 µs | 0.6 to 1.0 µs | 0.6 to 1.2 |
| grotesk `LOWER`, `customGlyph` (proposed) | 32 inputs | 0.74 µs, 0.80 µs | 2.0 µs, 1.8 µs | 2.7, 2.3 |
| grotesk `poly`, `ring`, `band`, `path` | 32 inputs | 0.06 to 0.32 µs | 0.22 to 0.93 µs | 2.0 to 3.9 |
| grotesk `buildFace` | 20 faces | none | 180 µs | |

The grotesk rows are from `check.js grotesk scripts/bench-port/fixtures/grotesk-ref`.

The sub-microsecond rows mostly time the loop that calls them. `traceRay` is refused, so the checker does not time it; timed by hand while the kit still lowered it, unsoundly, it was 42 ns against 66 ns, 1.6 times. The interpreter takes 4.5 s for scene's frame and 6.5 s for the epiano render (one run of `kit/interp` on that input).

## What is here

| Path | What |
|---|---|
| `tasks/synth/`, `docs/synth/task.md` | the synth task; a leg also gets the package's Dialect, Grammar and five presets |
| `fixtures/synth-ref/` | a reference for all of synth, with proposals.js. **Never given to a leg** |
| `docs/<task>/task.md`, `docs/rules.md`, `LEG-PROMPT.md` | what a leg is told: goal, rules R1 to R5, no worked solution |
| `tasks/<task>/signatures.js` | the declared entry signatures (a leg gets a copy) |
| `tasks/<task>/spec.js` | the oracle (the original JavaScript, shaped to the signature) and the inputs. Never given to a leg |
| `setup.js`, `run.sh` | the leg's folder (grotesk-trial's kit page list, plus `lower/README.md`) and the launcher |
| `check.js`, `checker/` | `source.js` (the leg's files as units, and places), `dialect.js`, `lower.js` (tiers, together, GLSL), `differential.js`, `timing.js`, `proposals.js`, `proposed.js`, `seed.js`, `leg.js`, `format.js`, `spec.js` (codes BP100 to BP180) |
| `fixtures/lens-ref/` | a reference for `indices`, `sag`, `firstOrder`, `traceRay`, `atPlane`. **Never given to a leg** |
| `fixtures/scene-ref/` | a reference for all of scene. **Never given to a leg** |
| `fixtures/grotesk-ref/` | a reference for all of grotesk: 7 entries pass declared, 7 only under a proposal, and the 3 with no declared signature under theirs. **Never given to a leg** |
| `test/`, `prerelease/` | the checker on the lens and grotesk references and broken copies; a leg's folder; the references on every input |

## What the references found

From writing them (2026-12-03). Reproduce a pass with `node scripts/bench-port/check.js lens scripts/bench-port/fixtures/lens-ref` and the same for `scene`; each refusal below was seen by lowering that construct through the harness.

- **Objects of different shapes are the worst wall.** A helper that returns `{ ok: false }` on one path and `{ ok: true, v: 1 }` on another is typed as a union, and its caller cannot read even `ok` (L002 "has no member"). Writing the absent field as `null` makes a union that no optional key of a declared result takes (L003). The lens reference's `trace` returns one flat shape with sentinels, and a second function rebuilds the original's shapes for the entry.
- **Not writable:** `let prev = null` later given a record (L003); `let t;` (L012); `[a, b] = [b, a]` (L012); assigning a parameter or a record's field (L013); `{ ...r }` (S109); a local arrow (S111); a template literal (S104); default parameters (S114); `.map`, `.reduce` on a list (L002, then L005 whose tip reads "Callbacks are allowed only in .", an empty list); `toFixed` (L002). `"a " + <number>` is accepted.
- **Reads are possibly empty** (`surf[surf.length - 1]`, `s.n[w]`: L008, `??`), while `??` on a constant index of a list literal is L003 "never empty".
- **A trace is CPU tier whatever its loop**: it builds its path with `push`. `firstOrder`, `indices`, `sag`, `atPlane` are strict Bench, once `.map` over three wavelengths is written out.
- **Strict Bench is nowhere near a GPU.** As written every entry is R001 (f64). Retyped to f32, structs and lists are R002, and so is every `Math.<fn>` call ("only a Dialect's bare intrinsics have a spelling"). Even `sag` does not reach GLSL.
- **The whole picture fits the budgets**: scene's `photograph` matches the original exactly, at most 2,193,640 steps and 46,319 list items of 10,000,000 each (`check.js scene scripts/bench-port/fixtures/scene-ref photograph`); the interpreter takes 4 to 10 s for one frame on this Mac. It needed no sort (written by insertion), CPU-tier text to read `"#rrggbb"`, and `fromUtf16Codes` to write rows.

### The synth reference (2026-12-03, leaf `7jbTk1`)

`node scripts/bench-port/check.js synth scripts/bench-port/fixtures/synth-ref`: 13 of 15 declared entries pass (6 Bench, 7 CPU tier); `order` and `orderedOps` pass only under a proposal, and the 4 entries with no declared signature pass under theirs. `renderPatch` matches the original, per-sample state and all.

- **A list built at run time cannot cross a result inside `opt`**: `order` and `orderedOps` return a list or null, so the declared signature is unmeetable (L003). The reference proposes `{ ok, names }`.
- **Records are values**: `release` and `stepEnv` return new envelopes; the renderer stores them back in a list, voices too. `shift` and `splice` are written out; `sort` is an insertion sort; `new Float64Array(frames)` is pushes.
- **An enum field is very hard to move between records.** A made envelope typed `stage: "attack"` cannot be overwritten by a released one; three returns with three literals make a union whose `level` cannot be read (L002); `let stage = e.stage` then `stage = "decay"` is a plain `str` that the declared result refuses (L003). What worked: one `stageOf(k)` ternary through which every stage is made.
- **A helper's types depend on who calls it.** A pair written `[a, b]` is never empty at 0 and 1, one from a signature `list("str", 2)` may be; an index loop's reads stop narrowing once the body hands any growable list to a function, so `for…of` or `?? <default>` appears in `order` and `encodeWav` only because of a caller. A length alias (`const frames = samples.length`) does not narrow.
- **Kit fault: a record holding built lists, handed whole to a helper that reads one into a new list, is refused with false diagnostics** ("nothing pushes onto it" at every empty list) and no true one. Smallest case: `make = (xs) => { const out = []; for (const x of xs) out.push({ n: x.n }); return { ops: out }; }`, `use = (p) => { const names = []; for (const o of p.ops) names.push(o.n); return names.length; }`, `use(make(xs))`. Passing the list itself (`use(make(xs).ops)` inline, or helpers that take lists) works; the reference's helpers take a patch's lists for this.
- **Not available**: object keyed by name, tuple of unlike values, byte arrays, `DataView`, template literals, spread of a record.
- **Budgets against real audio.** The epiano preset's whole phrase at 44,100 Hz (3.5 s, 156,114 samples) fits: 4,022,965 steps, 25.8 a sample. The pad preset's (7.5 s, 331,191 samples, up to 8 voices of 4 operators) does not: 70.5 steps a sample, and only the first 141,821 samples (3.2 s) fit in 10,000,000 steps. `encodeWav` of the longest render the package allows (20 s at 96,000 Hz, 24 bits) uses 9,600,060 steps and 5,760,060 list items. The interpreter takes seconds for one real render.
- **GPU**: nothing here is near one; every strict-Bench entry that takes a record is R001/R002 as in the other tasks.

### What the checker's own faults hid

Fixed 2026-12-03 (leaf `7jbTk1`): the checker never ran the IR verifier, so Kernels holding `unknown` types passed. With it, `fixtures/lens-ref`'s `traceRay`, `legs/lens-haiku`'s `curvature` and `legs/lens-sonnet`'s proposed `spotReport` were VERIFIER REFUSES (V003) though their emitted code matched the original: a kit bug in lowering, since fixed. With correct types `traceRay` is refused (L003): it returns a union of records holding a built list, and a list's maximum does not cross a union. `proposals.js` also ran in the checker's own process before the declared signatures were judged.

From the grotesk reference (reproduce with `node scripts/bench-port/check.js grotesk scripts/bench-port/fixtures/grotesk-ref`):

- **No list of contours leaves a function.** Every entry that returns contours, built at run time, is L003 at its signature (growable inside a list item): `ring`, `shift`, `shear`, `rot180`, `fromPathData`, `notdef`, `customGlyph`. The proposals give all nodes in one list and where each contour ends. `band`, `poly` (one contour) and `buildFace` (glyphs holding only numbers and strings) pass declared.
- **Strings are exact.** `"" + <number>` writes what the original's template literal writes (`r1` rounding, `-0` as `0`): `pathData` and every glyph's `d` match character for character. `fromPathData` parses digits by hand from `utf16Codes()` (no `Number`, no regex); `String.fromCodePoint` is two units by arithmetic.
- **A list's item type depends on the order its strings were first met**: `{ t: "x"|"y" }` and `{ t: "y"|"x" }` lists are two types (L003, L014). The reference makes every node's `type` through one ternary. This looks like a kit bug.
- **Also met**: literals of different lengths at one helper are L014; a list a helper returns cannot be pushed by another (L020), so the caller writes the start node; the space's empty contour list is a list made and popped (a bare `[]` has no type); `pt[0] ?? 0` is required for a declared pair and refused for a literal one.
- **A list spread of a call's result recorded no effect** (a kit bug, fixed 2026-12-03): `[...<fn>(x)]` was V007 under the IR verifier. The reference, written before the fix, joins contour lists with a function.
- **The passing entries do not lower together** (L014): `bounds` and `pathData` take a bounded list as entries and a growable one from `buildFace`.

## Traps

- **A leg's entry emits as a function that calls itself (a depth trap at once)** → a slot id equal to a helper's name collides in emitted JavaScript; keep the wrapper's id `entry.<name>`. (confirmed 2026-12-03)
- **`npm run typecheck` pulls the untyped example originals in** → `tasks/<task>/spec.js` imports them by URL at run time; don't make that a static import. (confirmed 2026-12-03)
- **`npm run typecheck` reports errors in a reference** → each fixture file starts `// @ts-nocheck`; keep it. (confirmed 2026-12-03)

## Legs

`legs/<task>-<model>/` keeps the eight blind legs of 2026-12-03 as they handed in (their code, proposals, report and checker log). Lens and scene results: [the findings](../../project/2026-12-03-bench-port-findings.md). Synth and grotesk results, and all legs' feedback: [the inventory](../../project/2026-12-03-bench-feedback-inventory.md); their four logs end with one rescore made after the leg ended.
