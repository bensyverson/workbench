# Chapter 2 plan: Bench as an application language (2026-12-08)

Bench goes from a toy language in a browser to a credible application language: a Program uses declared host capabilities (files, pixels, date, persistence, later GPU, devices and network), and a second backend emits C. The design is [the converge](2026-12-08-chapter-2-converge.md) with Ben's rulings, built on [the brief](2026-12-08-chapter-2-brief.md) and its two takes ([fable](2026-12-09-chapter-2-design-fable.md), [opus](2026-12-09-chapter-2-design-opus.md)). Read the converge before working any leaf.

## What binds every leaf

- **Ben's brief rulings** (the brief, rulings 1 to 7): declared capabilities; events are the semantics, streams a handle; a C backend using the environment's compiler, no large dependency; regex and Unicode bridge to the host with logged results; replay guaranteed across hosts, live transfer not; **rewind comes for free and never bends a design**; no package JS.
- **The converge rulings (2026-12-08):** a capability is declared **by use** (the checker derives the set from `host` types, Control kinds and calls; nothing is written to say so); persistence is **`persist` state fields**; **pixels first** (stage 1 is CPU pixels from `Bytes` in the state; GPU textures are stage 6); the C engine runs as a **child process** over a pipe, no `unsafe`.
- **Every capability ships with its simulator, its place row and its dogfood, or not at all.** Headless defaults are deterministic.
- **Each stage closes on a blind dogfood with a non-game leg** ([dogfooding.md](dogfooding.md); Sonnet plus at least one Haiku, never Opus; trial metrics on every leg; changes ganged into one run).

## Order and why

v1 closes first. Stage 0 (paper, spike, probes) runs beside v1's tail because it changes no shipped file. Stage 1 waits for the JS kit's retirement (`r5jDw0`): `i64` and packed `Bytes` change the spec its tests were written to, and nobody should owe that kit parity. Stage 2 builds the host contract on stage 0's paper findings. The C track (3, then 4) follows the spike and runs in parallel with 1 and 2; the child-process ruling means the bridged string primitives are ported before the engine needs them. Stages 3 to 8 are placeholders, each detailed from the dogfood before it.

Imported into `job` on 2026-12-08 as root `UMJPBs`; the tracker is the plan from then on.

```yaml
tasks:
  - title: 'Chapter 2: Bench as an application language (host capabilities, a C backend)'
    desc: |
      Bench goes from a toy language in a browser to a credible application language. The design is project/2026-12-08-chapter-2-converge.md (read it first), with Ben's rulings recorded there and in project/2026-12-08-chapter-2-brief.md. The plan's prose is project/2026-12-08-chapter-2-plan.md. v1 (hgvI5J) closes first; stage 0 runs beside its tail.
    children:
      - title: 'Stage 0: paper, spike, probes (beside v1''s tail)'
        ref: s0
        desc: |
          Buys the information stages 1 to 4 depend on, without touching shipped code: a paper dogfood of the host contract, a LIR-to-C spike, and probes of the Claude.ai artifact host. Detailed in its leaves.
        children:
          - title: 'Draft the host package and its rules for the paper dogfood'
            ref: s0draft
            desc: |
              Why: the paper dogfood (next leaf) needs a draft to write against; per AGENTS.md's dogfood ruling, a design is used by fresh agents before it is frozen.

              What: a draft of the built-in `host` package as Bench text (records, unions, opaque `Blob`, `WallTime`, the `.file` Control kind and `drop` gesture, outcome unions with `.refused` and `.failed`, `persist` fields, `i64`/`u64`, packed-`Bytes` accessors such as `u32le`), the rules as a checkable list (what is logged, when an effect runs, what headless simulates), and the `wb run` fixture verbs (`pick`, `now`, `respond`, `deny`) as a doc. Plus a second, alternative declaration draft (a `host` block beside `ui`, per the fable take) given to the legs as friction data only: Ben ruled declaration by use.

              Already decided (project/2026-12-08-chapter-2-converge.md, agreements 1 to 10 and rows 1 to 9): four kinds (inputs, effects, resources, calls whose results are logged); declaration by use, so the by-use draft is the design and the `host` block draft is friction data only (check.sh checks the by-use draft); file pick is a `.file` Control and a `drop` gesture; outcomes carry their request; no affine or linear types, handles are copyable ids; a `Blob` hashes once at birth; `i64`/`u64`; no catchable traps, outside failures are values; persist fields; `WallTime` found by type; effects run after the instant commits, never on replay, and a rewind never undoes one; refusing hard only for calls and essential resources. Ben: rewind comes for free and never bends a design.

              Seams: a new folder under project/ or scripts/ for the draft and a check.sh the legs run (a stub checker, or `wb check` with the draft package stubbed, whichever is cheaper); no edit to kit/, crates/ or guide/.

              Placeholders, not examples, in every snippet the legs read (memory: placeholders-not-examples). Serve a non-founding workbench: the CSV explorer and habit tracker are the test cases, never DMG's vocabulary.
            criteria:
              - The draft package, rules list, fixture verbs and alternative declaration draft are committed
              - check.sh exits 0 on a known-good sample Program and nonzero on a known-bad one, shown by running both
          - title: 'Paper dogfood: four blind legs write Programs against the host draft'
            ref: s0paper
            blockedBy: [s0draft]
            desc: |
              Why: find where the capability contract misleads before any of it is built (AGENTS.md: dogfood our own designs before locking them in).

              What: blind legs (Sonnet and at least one Haiku, never Opus; the kit's docs plus the draft, the task, the rules and check.sh, memory blind-legs-get-kit-docs) each write one Program on paper: a CSV explorer of the person's own file (non-game), a habit tracker using date and persist (non-game), a photo filter (image in, pixels out, file out; non-game), a CHIP-8 machine loading a ROM (game). Each reports how hard it was, what it guessed and where the rules misled. Review by hand; the size of the massage is a finding. Record trial metrics per leg.

              Read the legs as design research (project/dogfooding.md): a guess is friction in our docs, not a spec. Findings go in a dated findings doc, with the changes to the draft that stage 2 builds from.

              Out of scope: building anything.
            criteria:
              - A findings doc names each leg's model and records its friction, guesses, massage size and metrics, and the draft changes they call for
          - title: 'Spike: emit C from the LIR for two Programs and run it as a child process'
            ref: s0spike
            desc: |
              Why: stages 3 and 4 (the C engine and export) rest on three unknowns: whether C from the LIR holds bit-exact parity with the LIR interpreter under the environment's compiler, what compiling costs, and what a bridge callback costs over a pipe. Ben ruled the C engine a child process (no unsafe; a crash cannot take wb down).

              What: a disposable emitter for the LIR the FM voice (scripts/interp-speed/fm.bench, `voice`) and the optics port (scripts/interp-speed/optics-driver.bench) use; compile with `cc -std=c11 -O2 -ffp-contract=off`; run as a child process fed inputs over a pipe; compare values and state hashes with the LIR interpreter; time compile, a step, and a round trip that calls one bridged primitive (rt_prim) back in the parent. Answer: is parity exact; how long is a compile; is the per-step pipe cost negligible at audio block rate; how often do the gallery's Programs cross the bridge per step (`LirEngine::bridge_calls()`, crates/bench-lir/README.md 'The counter'), and so which primitives must be ported before the engine is useful.

              Already decided: C from the LIR in the same 32-bit memory layout (converge rows 8, 12, 13); idiomatic interface, mechanical body.

              Seams: crates/bench-lir (read-only), a scratch crate or script; the runner uses no `unsafe` (the workspace denies it, Cargo.toml). The code is disposable unless the findings say keep it.
            criteria:
              - A findings doc says whether values, traps and state hashes match the LIR interpreter at every step of both Programs, with the command that reproduces it
              - The same doc gives compile time, per-step pipe cost, a bridge round trip's cost and the bridge-crossing rank, each with its command
          - title: 'Probe the Claude.ai artifact host for stage 2''s capabilities'
            ref: s0probe
            desc: |
              Why: the place matrix in the converge doc marks several artifact facts unverified; stage 2 maps file in, persist and the published declaration onto the artifact host.

              What: a probe artifact (private) that tests, in Safari and Chrome: `<input type=file>` and drop inside the sandbox; a `db` per-person round trip and its latency, and how it shapes a persist value; Web MIDI and `getUserMedia` under the frame's permissions policy; what the `desktop` capability offers for files. Read the host's own contract with describe_capabilities first. Results in a dated findings doc; the place matrices in the two takes (project/2026-12-09-chapter-2-design-opus.md section 1.4 and -fable.md 'Each place') are corrected in place as marked block quotes.

              Seams: the claude-artifacts tools; project/2026-12-08-claude-ai-probe-findings.md is the earlier probe to build on.
            criteria:
              - A findings doc records, per browser, file input and drop, the db round trip and latency, Web MIDI and getUserMedia, and desktop files
              - The takes' place matrices carry the corrections
      - title: 'Stage 1: Bytes, pixels and checkpoints'
        ref: s1
        blockedBy: [r5jDw0]
        desc: |
          Ships emulators, automata at scale, image processing over bundled images and dense heat maps, with no host contract. Waits for the JS kit's retirement so nobody owes it parity. Detailed in its leaves.
        children:
          - title: 'Packed Bytes in the interpreters, byte accessors, and file constants of Bytes'
            ref: s1bytes
            desc: |
              Why: the interpreters hold `Bytes` as a `Vec<Val>` of 16-byte values (crates/bench-rt/src/value.rs:30) and charge a cell per byte, so a 1920x1080 RGBA buffer is 8.3M of the 10M-cell budget; data files refuse `Bytes` ([settle.file-types]). Pixels, emulators and binary formats all need cheap bytes.

              What: a packed `Bytes` value in bench-rt and bench-eval (the compiled LIR already packs it, crates/bench-lir/README.md); cells charged one per 16 bytes in every engine alike (rewrites [decide.budgets]); core accessors `Bytes(count:)`, `u16le`/`u32le`/`i32le`/`f32le`/`f64le` and their `be` forms with setters on a var, `fill`, `copy(from:, at:)`, each trapping `index` out of range; `file <c>: Bytes = "<path>"` constants. LANGUAGE.md and MODULES.md updated; the parity bar (same_on_all) covers every engine.

              Seams: bench-rt (`Val::List` holds both lists and `Bytes` today, value.rs:30-31: a packed form needs its own case or representation, the builder's call), bench-eval, bench-ir lowering, bench-lir, bench-wasm, the binary codec. The cell rule is [decide.budgets] (crates/bench-eval/README.md, about line 84); the file-type refusal is [settle.file-types] (kit/bench/MODULES.md). No JS kit work. Serves the CSV explorer and an image filter, not only an emulator. TDD, strictly red/green.
            criteria:
              - Parity tests show every engine gives the same values, traps and cell counts for the new accessors and budget rule
              - A test with a bundled Bytes file constant gives the same bytes headless (wb run) and through the page's core
          - title: 'i64 and u64'
            ref: s1i64
            desc: |
              Why: the date's epoch milliseconds, file sizes and money in cents past $21M pass a 32-bit int; the reason they were left out (JavaScript has no cheap 64-bit integer) leaves with the JS kit.

              What: `i64` and `u64` beside u8..u32 and int ([types.table]); `int` stays 32-bit. IntTy gains I64 and U64 (crates/bench-ir/src/types.rs); bench-rt reads U64 as bits by type; the LIR has I64 already, overflow checks on wasm need a sequence for `*`; canonical JSON writes them as strings (the kit's JSON holds numbers as f64, crates/wb-base/src/json.rs); `f64(<i64>)` traps `conversion` unless exact, with a named rounding form; the GPU refuses them (R002 lists u8, u16 and i16 today, crates/wb-commands/src/help_codes.txt: extend it). Serves the habit tracker's epoch milliseconds and the CSV explorer's file sizes. Land alone if it runs wide (fable's risk note).

              Risks: IntTy's bounds API returns i64 (`max()`, `fits_in`, crates/bench-ir/src/types.rs), so U64's maximum is not representable: that API needs reshaping. The LIR's I64 is crates/bench-lir/src/lir.rs:17-22. The name of the rounding conversion is the builder's call, recorded in LANGUAGE.md.
            criteria:
              - Parity tests cover arithmetic, overflow traps, conversion and JSON for both types on the tree, IR, LIR and wasm engines
              - A test shows a gpu function using i64 refused with R002
          - title: 'State hashed at checkpoints, not every step'
            ref: s1hash
            desc: |
              Why: every step hashes the whole state (crates/wb-run/src/run/instant.rs:239), about 8 ms a step for 1 MB compiled (backlog, measured 2026-12-07); a framebuffer in the state cannot run. Ruling 6: rewind and hash verification are dev tools at checkpoints.

              What: a record's hash list becomes sparse and self-describing: each step keeps its instant and inputs; a hash is kept at checkpoints, rebuilds, a stop and the end; replay recomputes wherever the record has one, so old per-step records still replay. `RunOptions` hash_every (step | checkpoints | end) and `wb play --hash-every`; the page defaults to checkpoints, the parity suite and golden tests to step. Recovery checks its base and end. N005 names the first differing interval; `wb replay --bisect` reruns it per step. The record carries `hashEvery`.

              Checkpoints are today's: every `checkpoint_every` of T (default 1 s, `RunOptions`, crates/wb-run/README.md), plus each rebuild, a stop and the end. Whether the hash cadence should differ from the rewind cadence is the builder's call, stated in the README.

              Seams: wb-run (instant, record, replay, recovery), wb-core's session, web/ recovery, the goldens (tests/golden/seeded.txt stays per-step). Serves any long-running non-game workbench (the epidemic explorer is the gallery's). Measure before and after; on this machine more than half a budget counts as failing (Ben's M1 Air is the target).
            criteria:
              - Old per-step records replay unchanged, shown by the existing goldens
              - A measured step on a 1 MB state no longer pays a hash, before and after, with the command that reproduces it
              - Tests show N005 naming the first differing interval and wb replay --bisect naming the step
          - title: 'The image node: RGBA Bytes drawn on a 2D canvas, a PNG in shot'
            ref: s1image
            blockedBy: [s1bytes, s1hash]
            desc: |
              Why: pixels out, the limits doc's second wall. Ben (2026-12-08): stage 1's surface is the CPU; GPU textures are stage 6.

              What: the reserved `image` Node case ([node.reserved], kit/bench/VIEWS.md:65): `image(width:, height:, rgba: <Bytes>)`, through wb-ui and wb-abi to web/, drawn with putImageData, the pixels carried in the frame's blob and copied only when changed; `wb run`'s shot writes it to the PNG; the backlog's "image node" entry is retired. A size cap and its diagnostic are the builder's call, stated in VIEWS.md.
            criteria:
              - A 256x256 image updated every frame takes under half its frame budget on the dev machine (the M1 rule), measured with its command
              - wb run shot shows the image node's pixels
          - title: 'Stage 1 dogfood: reaction-diffusion, an image filter and CHIP-8'
            ref: s1dog
            blockedBy: [s1bytes, s1i64, s1hash, s1image]
            desc: |
              Why: the stage's definition of done (each stage closes on a blind dogfood with a non-game leg).

              What: blind legs build a reaction-diffusion workbench at 256x256 (non-game), an image filter over a bundled image (non-game) and a CHIP-8 emulator with a bundled ROM (game), per project/dogfooding.md. Each runs within budget on Ben's M1 Air, and each record replays across the tree, IR and compiled engines. The best leg per task joins the gallery (memory examples-should-showcase); guide/start.md and wb help limits drop what the stage unlocked.
            criteria:
              - A findings doc records each leg's model, friction and metrics
              - Each leg's workbench runs within budget on Ben's M1 Air, timings recorded
              - Each leg's record replays on the tree, IR and compiled engines
              - The best leg per task is in the gallery and the limits text in guide/start.md and wb help limits is updated
      - title: 'Stage 2: the host contract with file in, date and persist'
        ref: s2
        blockedBy: [s0paper, s0probe]
        desc: |
          Ships a person's own data, anything about today, and prefs kept between visits: wb-host (capability sets, offers, refusal, the resource table, blobs, portable records), the .file Control and drop gesture, WallTime, persist fields, simulators and wb run fixture verbs, the artifact declaration computed from the capability set (grows v1's 8vGG9N), and json, csv and date packages written in Bench. Nothing in a Program declares a capability: the set is derived from use (Ben's ruling), and the artifact declaration is computed from that set. Placeholder: detail it into leaves from the paper dogfood and the probes, per the converge doc's section 'The stages'. Its dogfood: the stage 0 tasks built for real, headless and in an artifact, the habit tracker reopened the next day, and a guide-trial arm.
        children:
          - title: 'Detail stage 2 from the paper dogfood and the artifact probes'
            desc: |
              Write stage 2's leaves (planning.md) from the converge doc and the stage 0 findings: what the legs stumbled on changes the draft before it is built. Import them under this stage.
            criteria:
              - Stage 2's leaves are imported, each passing planning.md's read-as-its-builder check, recorded in the import note
      - title: 'Stage 3: the C engine in wb, as a child process'
        ref: s3
        blockedBy: [s0spike]
        desc: |
          bench-c (the emitter from the LIR, node goldens, bench-math in C held bit-exact), compiler discovery with a conformance check, --engine c as a child process over a pipe (Ben's ruling: no unsafe), the parity bar on clang and gcc, arm64 and x86-64. The bridged primitives the spike ranks are ported into the LIR or Bench first. Dogfood: a headless lens sweep (non-game) and an offline FM render, timed against the IR engine. Placeholder: detail from the spike's findings.
        children:
          - title: 'Detail stage 3 from the C spike'
            desc: |
              Write stage 3's leaves from the spike findings and the converge doc (rows 8, 12, 13; the C backend section of each take), including a leaf that ports the spike's top-ranked bridged primitives into the LIR or Bench, ordered before the engine. Import them under this stage.
            criteria:
              - Stage 3's leaves are imported, each passing planning.md's read-as-its-builder check, recorded in the import note
      - title: 'Stage 4: the C export, a command-line tool'
        ref: s4
        blockedBy: [s3, s2]
        desc: |
          wb export c: a header of named structs, open/init/step/close, no globals, warning-free C11; the generated schedule for a fixed composition; a CLI platform (argv, stdin, files, date, persist in a file); strippable budgets; a native record that replays in the page. Dogfood: the CSV explorer as a CLI (non-game); a leg writes main.c from the header alone. Placeholder: detail once stage 3 lands.
        children:
          - title: 'Detail stage 4 from stage 3'
            desc: |
              Write stage 4's leaves from stage 3's findings and the converge doc. Import them under this stage.
            criteria:
              - Stage 4's leaves are imported, each passing planning.md's read-as-its-builder check, recorded in the import note
      - title: 'Stages 5 to 8: text calls, native window and GPU, devices and streams, network'
        ref: s5
        blockedBy: [s1, s2]
        desc: |
          Outlines in the converge doc's 'The stages' table: 5 text calls (a results table keyed by function, provider version and arguments; the open risk that headless and native hosts lack regex, which may reopen ruling 4); 6 native window and GPU (Cocoa and Metal first, textures from Bytes and Blob); 7 devices and streams (MIDI out, the microphone as a stream whose port max is the credit); 8 network and others (fetch where allowed, room, shared db, sample, mcp). Each opens by detailing itself from the dogfood before it.
        children:
          - title: 'Detail stage 5 (text calls) from stages 2 to 4'
            desc: |
              Write stage 5's leaves, starting with a probe of regex and Unicode on headless wb and each native OS (the converge doc's open risk). If the gap is large, take the case for a kit regex engine over the checked subset to Ben before building. Later stages are detailed the same way when this one closes.
            criteria:
              - Stage 5's leaves are imported, each passing planning.md's read-as-its-builder check, with the probe's answer recorded
```
