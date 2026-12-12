# Where code belongs: pure Bench, target code, or a linked library (2026-12-12)

A guideline for agents, built only from rulings the repo already holds; it settles nothing new. Ben asked for it after stage 4's C export grew a 2,500-line hand-written JSON codec (`crates/bench-export/c/json.c`) while Bench has a `json` package, and after the stage 4 plan said the export refuses `Decode`/`Encode` (corrected in [the leaves doc](2026-12-11-stage-4-leaves.md), top block). Where the repo is silent or its documents disagree, the text says **Open for Ben** and the list at the end carries a recommendation each.

## The three homes

| Home | What it is for | Test |
|---|---|---|
| **Pure Bench** | Computation that must give the same answer on every engine (tree, IR, LIR, wasm, C, GPU). Every kit package is here: `json`, `csv`, `date`, `png`, `wav`, `shade`, `units`, `view`, `workbench` (`bench/packages/*/README.md`: "Written entirely in Bench, so it ... on every engine"). | It lowers to any backend, so no place has to be asked. |
| **Target code per place** | The platform functions a place provides for what touches the place: files, clock, store, pictures, the page's DOM and canvas, a custom element ([host.kinds]; `web/README.md` "the thin layer"). Written in the place's language: JS in `web/`, Rust inside `wb`, C for the export's CLI platform. | The work needs the place and cannot be expressed as computation. |
| **Linked library** | A vendored or system dependency behind a platform function, for work that is large, security-sensitive or standardized: Wuffs (decode), `stb_image_write` (encode), libjpeg-turbo with libpng as the option a build links for speed ([host pictures plan](2026-12-10-host-pictures-plan.md), "Ruled"). | The format is standard, a hardened library exists, and hand-writing it would be big or unsafe. |

Why the split: the page is JS, `wb` is Rust, a C build is "100% emitted C, linked to the libraries it needs, with no Rust in it" (Ben, 2026-12-09, [converge](2026-12-08-chapter-2-converge.md), end). The only outside code a C build links is "a library for what the host truly answers (text calls, ruling 4; the platform's files and clock)". The seam between a Program and any of this is the platform function, so a build can link another library behind it.

## The decision procedure

Ask in order; the first yes decides.

1. **Does it touch the place** (a file, the clock, the store, a picker, the DOM, a canvas, a device)? Target code, as a platform function behind a `host` capability. The Program never declares it: the kit derives the set from use ([host.by-use], Ben 2026-12-08, converge ruling 1). A capability ships with a deterministic simulator and its row in the place matrix, or not at all (converge agreement 3).
2. **Is it a standard format with a hardened library, and is the pure-Bench version slow or unsafe at the sizes that matter** (pictures: a 1024x1024 noisy RGBA PNG needs 13.3 M steps, past one call's 10 M budget; `bench/packages/png/README.md`, "A large picture")? A linked library behind a platform function. Ask Ben before adding it; each dependency is security and maintenance surface (CLAUDE.md "Dependencies"; the pictures plan shows the ask-first shape).
3. **Does it have to give the same bits on every engine** (math, a parser, a codec you ship or compute, replayable state)? Pure Bench. bench-math was ported to C bit-exact, not bridged ([bench-c README](../crates/bench-c/README.md), "bench-math in C"); every bridged primitive is ported into the LIR or Bench, and an export refuses an unported one by name (converge row 13).
4. **Must it run before a Bench Program can, or does it hold the engine's own structure** (the canonical state hash, the run object, the schedule)? Target code in the engine's language; for the C export that is C in `crates/bench-export/c/`, emitted or shipped as text, never a Rust call.
5. **Is it data whose type the Program's own types describe, so it must walk an arbitrary type** (the state hash, the store file, a record's input as JSON)? Bench cannot do this itself: it has no reflection over types and generics are for functions only (`bench/LANGUAGE.md` [gen.functions-only]). Use a descriptor table generated per Program, walked by one fixed routine (next section).
6. **Otherwise, pure Bench.** It is the default for anything computational.

## Never

- **A lasting JS escape hatch in package code.** Package code lowers to C, wasm and GPU, so it is Bench or another checked language, never runtime JS. The one allowed use is UI (a custom element), never the default, and every exception is called out loudly. A renderer is computation and may not be JS (AGENTS.md "No lasting JavaScript escape hatch", Ben 2026-12-03).
- **A Rust call from the C export.** Ben ruled the bridge was scaffolding: a call back to Rust cost about 20 us, and the playground crossed it 849 times a step ([C spike findings](2026-12-09-c-spike-findings.md), "The bridge" and the rank). A library the export links must itself be C.
- **A bridge crossing per element.** One crossing per picture is allowed (the pictures plan, "The C boundary"); one per pixel, per character or per row is not.
- **An undeclared dependency.** Nothing is vendored or linked without Ben's say and a version check: the Wuffs ruling is conditional on confirming "Wuffs's current release and the maturity of its JPEG decoder" before vendoring (the pictures plan, "Ruled").
- **A founding example's set as the floor.** Name a workbench beyond DMG, fields and data that the choice must serve (AGENTS.md "Serve more than the founding examples"). A guide or brief that says "at least what DMG does" gets the floor built as the whole.

## Rules for adopting a linked library

Taken from the Wuffs and stb rulings and the pictures plan; none is new.

1. Ask first, with the alternatives (the pictures plan weighed stb, libjpeg-turbo, libpng and Wuffs).
2. Vendor one file where possible (Wuffs is "a single C file, nothing to install"; stb is single-file), so there is nothing to install and the pixels match on every OS.
3. Pin the version and check it before vendoring; say in the export's README what was and was not verified (the plan says "verify when vendoring, and say so in the export's README").
4. The seam is the platform function, never the library's own API in Program-facing code, so a build can link the system's libraries instead.
5. A decoded outcome is logged like any input; replay never decodes again, and parity tests compare engines on one logged picture ("Replay and parity").
6. The place's library stays out of the other places: the pure-Rust codecs go in `wb` only, "never into the wasm core ... and never into a C export" (the plan, Ruled 1).

## Per-Program type walking: generated, table-driven or hand-written

Bench has no reflection, so code that must read a Program's state by its type has three shapes:

- **Hand-written per type** does not scale: it is a second description of each type.
- **Generated code per type** (the header's structs and the generated `.c` copy fields out) is right for the C API a person writes against (`2026-12-12-c-export-design.md`, "It hides it, at the cost of one shallow copy per read").
- **One table, one walker** is what the repo does for the state hash and the JSON codec: `crates/bench-export` turns a Program's state type into a `static const` descriptor table (`desc.rs`), and `c/hash.c` (314 lines) and `c/json.c` (2,520 lines) walk it. The leaves doc gives the reason: "One codec, one table (hash's), no second description of a type" (leaf `json`), and the table is made from the LIR's own layout so there are no second layout rules (bench-export README, "The hash").

Both walkers follow bench-rt's Rust output as the oracle (leaf `json`: "the Rust side ... is the oracle; this leaf ports it and diffs against it").

## Worked cases

- **The JSON codec in C.** Two halves. The text-to-tree half (RFC 8259 parsing) is what `bench/packages/json` already does in Bench, so bench-c could compile it into the export for free; the typed half (text to a value laid out by the Program's state type, and back) walks an arbitrary type and cannot be Bench (step 5). Whether the parser half should replace the C reader is **Open for Ben (1)**: the repo records no spike and no ruling, and I do not rule it.
- **Picture decode and encode.** Linked behind the picture platform function: Wuffs to decode, `stb_image_write` to encode in the C export; the browser's own codecs in the page; Rust crates in headless `wb` (the pictures plan, Ruled). Not refused: the "refused by name" reading in the stage 4 plan was never Ben's, and the export design still lists it as its Open question 1 although the leaves doc corrects it (**Open for Ben (2)**, resolved the same day: the design doc's question is marked resolved). The picture platform function and the header's Decode/Encode ports are leaf `iWppFI`.
- **The CSV reader.** Bench: `bench/packages/csv`, whose `begin`/`next` reads a bounded number of rows per call, so a large file is read in slices across steps (csv README, API table). It touches no place; the file arrives as a `Blob` the platform function reads.
- **A PNG encoder.** The repo says both: the `png` package stays "exact on every target and needs no host", for "a shipped or computed picture", and `host.image` takes "a person's photo" (the pictures plan, "What stays"). The package's encoder costs about 3 steps a pixel and "a picture over about a megapixel does not encode in one default call" (png README). So: `png` for small or computed images, the platform function for big ones. Where the line sits (and whether a Program must choose) is **Open for Ben (3)**.
- **SHA-256 for blob hashes.** Today it is hand-written per place: `wb_base::sha256` in Rust, `c/hash.c`'s in C (NIST vectors tested), and the CLI platform hashes file blobs with it (leaves doc, `platform`). No kit package has one, and the repo records no ruling on whether a Bench sha256 should exist. **Open for Ben (4).**
- **The store file and the clock.** Target code, C in the CLI platform: `time` and `localtime_r`, and the store as one JSON file in `wb run --store`'s format (leaves doc, `platform` and D5). Step 1.
- **The canonical state hash.** C, table-driven, in `c/hash.c`: it must be the same bytes as `bench_rt::binary::state_hash_with` on every engine, must read the state where it lies in the run's memory, and must walk any Program's type (steps 3, 4, 5).
- **A view's per-pixel loop.** Compile the computation and keep the view a light layer (Ben, 2026-12-12, job `wTLXC1`; the numbers that prompted it are in [the view-compile measurement](2026-12-11-view-compile-measurement.md): a 65,536-pixel coloring turned a 6 ms step into a 28 ms frame). The ruling is now recorded as a dated block in that measurement document (Open for Ben (5), resolved).

## Open for Ben

1. **Parser half of the C JSON codec.** Spike compiling `bench/packages/json`'s `parse` into the export in place of the hand-written reader in `json.c`, keeping the typed layer over the descriptor table? Recommend a time-boxed spike measuring size, speed and the failure text against `bench_rt` json (the oracle), because 2,520 lines is a lot to keep matching; not a ruling.
2. **Export design Open question 1** ([c-export-design](2026-12-12-c-export-design.md), end) still offers "refused by name" after its Corrected block. Recommend striking it and recording Wuffs/stb as the answer.
3. **Where `png` ends and `host.image` begins** for encoding. The repo gives a size rule of thumb (a megapixel) but no ruling. Recommend a one-line rule in `bench/HOST.md` [host.decode]: `png` for computed images under the step budget, `host.image` otherwise.
4. **A Bench SHA-256.** Two hand-written copies are traced (Rust, C); I did not check the page's. Recommend no change now: a blob hash is made by the place, not by a Program; revisit if a Program needs to hash.
5. **The 2026-12-12 view ruling is not written down** in `project/` or in `wTLXC1`'s measurement doc (which says only "Ben 2026-12-11 leans toward compiling view code"). Recommend the integrator records it as a dated block in that document.
6. **Whether the guideline binds on a library that is "hardened" only in the author's claim.** stb's own README warns against use where slow security fixes are an unreasonable risk (pictures plan, Ruled 2); the plan accepts it for encode only because it sees only our own pixels. Recommend stating that qualifier in the rule: a library that reads untrusted input must be one written for it.
7. **Whether step 2 should name a size threshold** for "large". The repo has the picture numbers only. Recommend leaving it to the ask-first rule.

## Proposed additions for Ben to accept (not applied)

Proposed two-line Local ruling for the head of `AGENTS.md`:

> **Choose a code's home before writing it.** Computation that must agree on every engine is Bench (a kit package if reusable); what touches a place is that place's platform function; a standard format with a hardened library is vendored behind one (ask first). Never JS in a package, a Rust call in the C export, or a crossing per element.
> Why and the decision procedure: [the guideline](project/2026-12-12-bench-target-linked-guideline.md) (Ben, 2026-12-12).

Proposed one-line row for *What to read, when*: `| Deciding whether code is Bench, per-place code or a linked library | [project/2026-12-12-bench-target-linked-guideline.md](project/2026-12-12-bench-target-linked-guideline.md) |`. A standing preference keeps that table short (memory: "AGENTS.md doc list stays short"), and the table excludes `project/` docs by rule ("Documentation practice"), so the row may belong nowhere; Ben decides.
