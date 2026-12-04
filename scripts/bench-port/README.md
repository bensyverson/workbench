# Bench port trial: rewrite real computation in Bench

The harness for steps 1 and 2 of [the pressure test plan](../../project/2026-12-03-bench-port-pressure-test-plan.md) (leaf `i0KTnc`): a fresh `claude -p` agent, given the kit's documents, a task, rules and a checker, rewrites a package's JavaScript computation in Bench, and a program judges the result against that JavaScript. Three tasks:

- **lens**: `examples/gallery/lens-bench/lensbench/optics/` (geometry, paraxial, trace and setup first; spots and fans after), 23 entries.
- **scene**: `examples/gallery/designed-camera/scene/optics.js` (the camera and its renderer), 7 entries.
- **grotesk**: `examples/gallery/grotesk/grotesk/` (outline construction: contours as nested lists, SVG path data as strings; primitives first, the lowercase, marks, custom glyphs and face build after), 17 entries.

No grotesk leg has run yet. The integrator runs the legs and writes the findings.

## Run a leg

```sh
scripts/bench-port/run.sh lens /private/tmp/i0KTnc-lens-sonnet sonnet
BENCH_PORT_BUDGET=10 scripts/bench-port/run.sh scene /private/tmp/i0KTnc-scene-haiku haiku
BENCH_PORT_SETUP_ONLY=1 scripts/bench-port/run.sh lens /private/tmp/i0KTnc-look sonnet   # lays the folder out, starts no agent
```

`<dir>` must be fresh, absolute and outside the repository and `~/.claude`; the sandbox off. Dogfood tiers: Sonnet and at least one Haiku, never Opus. `run.sh` writes `transcript.jsonl`, `stderr.txt`, `log.jsonl` (one line per checker run) and `wall.txt`; `scripts/lens-trial/metrics.js <dir>` reads a transcript's metrics.

## Check a folder

```sh
node scripts/bench-port/check.js <lens|scene|grotesk> <dir> [<entry> …]
```

Exit 0 clean, 1 something fails, 2 bad invocation, 3 the checker failed, 4 no folder. `BENCH_PORT_LOG=<file>` appends a JSON line; `BENCH_PORT_SCALE=<0..1>` runs that fraction of the inputs. A folder holds `bench/<file>.js`, an optional `proposals.js` and `REPORT.md`.

Each entry is **PASS** (with its tier and, in the CPU tier, each need with the leg's file and line, and why a Bench slot refused it), **REFUSED** (the kit's own codes at the leg's line), **WRONG** or **NEAR** (differs from the original by more than 1e-9; NEAR is at most 1e-4), **TRAP** (a run-time budget), **THREW**, **BACKENDS DISAGREE** (interpreter against emitted JavaScript, compared exactly: a kit bug), **KIT CRASH** **MISSING** or **NO DECLARED SIGNATURE** (below). The last line counts n of m entries, by tier and by group. The entries that pass are then lowered **together**, as one library would be. A Bench entry also gets what kit/lir would refuse for GLSL, as written and with its signature's f64 made f32. A proposed signature is judged apart and never counted as a pass of the declared one.

## Entries with no declared signature

Where kit/define's types cannot say the original's shape, the entry's `params` and `returns` are `null` and its note gives that shape: the checker's arguments and the result it expects. It reports NO DECLARED SIGNATURE and passes only through a proposal, counted as "more pass with a proposed signature"; a folder whose every other entry passes and whose open ones pass proposed is clean (exit 0). It is never part of the "together" line.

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

## What is here

| Path | What |
|---|---|
| `docs/<task>/task.md`, `docs/rules.md`, `LEG-PROMPT.md` | what a leg is told: goal, rules R1 to R5, no worked solution |
| `tasks/<task>/signatures.js` | the declared entry signatures (a leg gets a copy) |
| `tasks/<task>/spec.js` | the oracle (the original JavaScript, shaped to the signature) and the inputs. Never given to a leg |
| `setup.js`, `run.sh` | the leg's folder (grotesk-trial's kit page list, plus `lower/README.md`) and the launcher |
| `check.js`, `checker/` | `source.js` (the leg's files as units, and places), `dialect.js`, `lower.js` (tiers, together, GLSL), `differential.js`, `proposals.js`, `leg.js`, `format.js`, `spec.js` (codes BP100 to BP180) |
| `fixtures/lens-ref/` | a reference for `indices`, `sag`, `firstOrder`, `traceRay`, `atPlane`. **Never given to a leg** |
| `fixtures/scene-ref/` | a reference for all of scene. **Never given to a leg** |
| `fixtures/grotesk-ref/` | a reference for all of grotesk: 7 entries declared, 10 proposed. **Never given to a leg** |
| `test/`, `prerelease/` | the checker on the lens and grotesk references and broken copies; a leg's folder; the references on every input |

## What the references found

From writing them (2026-12-03). Reproduce a pass with `node scripts/bench-port/check.js lens scripts/bench-port/fixtures/lens-ref` and the same for `scene`; each refusal below was seen by lowering that construct through the harness.

- **Objects of different shapes are the worst wall.** A helper that returns `{ ok: false }` on one path and `{ ok: true, v: 1 }` on another is typed as a union, and its caller cannot read even `ok` (L002 "has no member"). Writing the absent field as `null` makes a union that no optional key of a declared result takes (L003). The lens reference's `trace` returns one flat shape with sentinels, and a second function rebuilds the original's shapes for the entry.
- **Not writable:** `let prev = null` later given a record (L003); `let t;` (L012); `[a, b] = [b, a]` (L012); assigning a parameter or a record's field (L013); `{ ...r }` (S109); a local arrow (S111); a template literal (S104); default parameters (S114); `.map`, `.reduce` on a list (L002, then L005 whose tip reads "Callbacks are allowed only in .", an empty list); `toFixed` (L002). `"a " + <number>` is accepted.
- **Reads are possibly empty** (`surf[surf.length - 1]`, `s.n[w]`: L008, `??`), while `??` on a constant index of a list literal is L003 "never empty".
- **A trace is CPU tier whatever its loop**: it builds its path with `push`. `firstOrder`, `indices`, `sag`, `atPlane` are strict Bench, once `.map` over three wavelengths is written out.
- **Strict Bench is nowhere near a GPU.** As written every entry is R001 (f64). Retyped to f32, structs and lists are R002, and so is every `Math.<fn>` call ("only a Dialect's bare intrinsics have a spelling"). Even `sag` does not reach GLSL.
- **The whole picture fits the budgets**: scene's `photograph` matches the original exactly, at most 2,193,640 steps and 46,319 list items of 10,000,000 each (`check.js scene scripts/bench-port/fixtures/scene-ref photograph`); the interpreter takes 4 to 10 s for one frame on this Mac. It needed no sort (written by insertion), CPU-tier text to read `"#rrggbb"`, and `fromUtf16Codes` to write rows.

From the grotesk reference (reproduce with `node scripts/bench-port/check.js grotesk scripts/bench-port/fixtures/grotesk-ref`):

- **No list of contours leaves a function.** Every entry that returns contours, built at run time, is L003 at its signature (growable inside a list item): `ring`, `shift`, `shear`, `rot180`, `fromPathData`, `notdef`, `customGlyph`. The proposals give all nodes in one list and where each contour ends. `band`, `poly` (one contour) and `buildFace` (glyphs holding only numbers and strings) pass declared.
- **Strings are exact.** `"" + <number>` writes what the original's template literal writes (`r1` rounding, `-0` as `0`): `pathData` and every glyph's `d` match character for character. `fromPathData` parses digits by hand from `utf16Codes()` (no `Number`, no regex); `String.fromCodePoint` is two units by arithmetic.
- **A list's item type depends on the order its strings were first met**: `{ t: "x"|"y" }` and `{ t: "y"|"x" }` lists are two types (L003, L014). The reference makes every node's `type` through one ternary. This looks like a kit bug.
- **Also met**: literals of different lengths at one helper are L014; a list a helper returns cannot be pushed by another (L020), so the caller writes the start node; the space's empty contour list is a list made and popped (a bare `[]` has no type); `pt[0] ?? 0` is required for a declared pair and refused for a literal one.
- **A list spread of a call's result records no effect** (a kit bug): `[...<fn>(x)]` is V007 under the IR verifier, which `npm test` and `npm run test:prerelease` switch on and `check.js` does not, so a leg never sees it. The reference joins contour lists with a function.
- **The passing entries do not lower together** (L014): `bounds` and `pathData` take a bounded list as entries and a growable one from `buildFace`.

## Traps

- **A reference passes `check.js` and fails the prerelease suite with V007** → the suite switches the IR verifier on; check with `node --import ./kit/test/verify-lowering.js scripts/bench-port/check.js …`. (confirmed 2026-12-03)
- **A leg's entry emits as a function that calls itself (a depth trap at once)** → a slot id equal to a helper's name collides in emitted JavaScript; keep the wrapper's id `entry.<name>`. (confirmed 2026-12-03)
- **`npm run typecheck` pulls the untyped example originals in** → `tasks/<task>/spec.js` imports them by URL at run time; don't make that a static import. (confirmed 2026-12-03)
- **`npm run typecheck` reports errors in a reference** → each fixture file starts `// @ts-nocheck`; keep it. (confirmed 2026-12-03)

## Legs

`legs/<task>-<model>/` keeps the four blind legs of 2026-12-03 as they handed in (their code, report and checker log). Results: [the findings](../../project/2026-12-03-bench-port-findings.md).
