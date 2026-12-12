# Stage 4 leaves: the C export, a command-line tool (2026-12-11)

Leaf `oHGrmH`, written by sonnet-plan4 for the main thread. Details stage 4 (`awoeat`) of Chapter 2 from [the converge](2026-12-08-chapter-2-converge.md) (rows 8 and 13, the stage table, Ben's rulings), the two designs ([opus 4.3 to 4.6](2026-12-09-chapter-2-design-opus.md), [fable's "idiomatic enough"](2026-12-09-chapter-2-design-fable.md)), [stage 3's plan](2026-12-09-stage-3-c-engine-plan.md) and [its dogfood](2026-12-11-stage-3-dogfood-findings.md). Nothing here was built or run.

> Imported 2026-12-11 under `awoeat` (17 leaves; `job show awoeat`): the tracker is the plan, not this YAML. The decisions in section 4 (D1 to D6) went in with their recommendations and are for Ben to confirm before the `design` leaf starts; `dec-compose` is a leaf of its own.

> **Corrected 2026-12-12 (session 99).** The claim that `Decode`/`Encode` are refused by the export was never Ben's ruling: it came from this plan's reading of converge row 13 (which is about unported bridged primitives). Ben ruled the opposite on 2026-12-10 ([host pictures plan](2026-12-10-host-pictures-plan.md), "Ruled"): the C export decodes with Wuffs and encodes with `stb_image_write`, behind a picture platform function; the headless `wb` has pure-Rust codecs. So photo-filter is an export target, the header emits the picture calls, and a leaf for the picture platform functions (vendored Wuffs and stb) is owed beside the CLI platform. Each mention below of Decode/Encode being refused is wrong. **Status 2026-12-12:** the header emits them (named, with no function of their own) and the picture platform function is built and vendored (leaf `iWppFI`; `crates/bench-export/README.md`); the run's calls into its `decode` and `encode` slots belong to the host leaf's run calls.

> 2026-12-12: the `design` leaf's result is [the C export's interface](2026-12-12-c-export-design.md), with draft headers in `scripts/export-draft/`. The paper dogfood of it (leaf `05G0Bk`: four blind legs) is in [its findings](2026-12-12-stage-4-paper-dogfood-findings.md), and the design and the headers are revised in place from it. It changes three leaf texts below (core: open runs init; host: `WallTime` is a `step` argument, not `host->now`; record: `wb_options.record`, not `<name>_record_*`), and finds habit-tracker's state has no map, optional or union (the hash leaf's "Serves" says it does; photo-filter has an optional, bench-export's KINDS source has the rest).

## 1. What stage 4 delivers, and what stage 3 already gives it

`wb export c <file>` writes a folder a person builds on: a header of named structs for the state and every port, `open`/`init`/`step`/`text`/`close` taking a run object (no globals, so two runs share a process), a body that is mechanical C, warning-free under `-std=c11 -Wall -Wextra` on clang and gcc, and a CLI platform (files, the date, `persist` in a file, saves into a folder). Budgets can be stripped, traps stay. A native run writes a record that replays under `wb play --replay` and in the page. The stage closes on the CSV explorer as a command-line tool, written by a blind leg from the header alone.

**Already built** (checked against the code, 2026-12-11): the emitter (`crates/bench-c/src/{unit,func,scalar}.rs`: `emit(&lir::Program, &Options) -> Emitted { c, math, platform, functions }`, no globals, `Cx *x` everywhere, `bench_begin`, trap record in the run block, the frame ceiling, `-DBOUNDS`; [README](../crates/bench-c/README.md)); all fourteen math functions bit-exact (`c/bench_math.c`); the platform seam for blobs (`bench_blob_size`, `bench_blob_copy`); the whole bridge retired, so **"the bridged primitives ported" is not a stage 4 leaf**: it ended in stage 3 (`czgkt5`, [the plan](2026-12-09-stage-3-c-engine-plan.md)); compiler discovery with its conformance check, the flags and the cache (`crates/bench-child`); the host package, its simulators and the verbs (`bench/HOST.md`, `wb-host`, `wb run --store --out --now --deny`); records and `wb play --record/--replay` (`crates/wb-run/src/log.rs`: `wb-run-record`); `wb bench run --out`; `guide/topics/batch.md`.

**Not built** (verified: `wb help export` is "no help topic, code or verb"; `grep export crates/wb-cli/src/main.rs` finds nothing; bench-c's README says "the export's header is a later leaf"): everything in the paragraph above. The one real gap underneath: **the session is Rust.** `bench_lir::session::Resident` (homes for `p` and the state, the copy of an `inout` state through a call, the port codec in `codec.rs`, the canonical state hash in `reader.rs` and `bench_rt::binary`) is what `--engine c` uses, and a C build has no Rust. Stage 4 rewrites that logic in C, generated from the types or table-driven. That is most of the work. Two simplifications: `p` is fixed at export, so the exporter runs the Rust codec once and embeds `p`'s home bytes as constants (opus 4.3, "params as constants"); and `Decode`/`Encode` (HOST.md: "pure-Rust codecs in `wb`, in no wasm core and no export") are refused by name.

**Serves, besides the founding examples** (DMG, fields, data): the CSV explorer (`examples/csv-explorer`, the dogfood), `examples/habit-tracker` (date, persist), `examples/photo-filter` (Bytes, Save), `examples/lens-bench` and `examples/workbench-page/{survey,camera}` (compositions), `examples/epidemic` and `examples/fm-synth` (pure numeric). Each leaf names which one it must serve.

## 2. The tasks block

Order and surfaces are in section 6. `Tier` is in each description's last line.

```yaml
tasks:
  - title: "Design the export's C interface, and draft its headers by hand"
    ref: design
    labels: [tier-opus]
    desc: |
      Why: stage 4's whole surface is an interface a stranger writes `main.c` against (stage table: "a leg writes main.c from the header alone"), and dogfooding.md says to put a design in front of fresh agents before it is frozen. Every later leaf builds the thing this leaf draws, so this is the cheapest place to be wrong.

      What: a dated design doc, project/2026-12-12-c-export-design.md, and hand-written draft headers in scripts/export-draft/ (as scripts/host-draft/ was) for three Programs that differ: the CSV explorer (examples/csv-explorer: file in, list events, text out), the habit tracker (examples/habit-tracker: WallTime, persist) and the photo filter (examples/photo-filter: Bytes, Save out). It settles, in the doc: the run object and its lifetime; open/init/step/text/close signatures; how the person gives time (a `Time` and `WallTime` argument), an event or value input and a file; how outputs and event outs come back; the status enum and the trap struct (kind, file, line, function; opus 4.5); accessors for lists, strings, maps, optionals and unions (never raw offsets; opus 4.5.2); naming (Bench names kept, `#line` directives, fable's six checks); memory: one caller-supplied buffer or a callback allocator, and what the run needs (bench-lir `footprint`); and the host table (Decision D1: a function-pointer table the caller owns, defaults shipped as C source).

      Already decided: no globals; C11 warning-free; C 100% emitted with no Rust (Ben, 2026-12-09); the platform is a second implementation of the run's schedule only for fixed compositions; `Decode`/`Encode` refused; budgets strippable, traps stay (converge row 13; opus 4.2).

      Out of scope: any emitter code. Risks: a header that mirrors the LIR layout leaks it; one that hides it costs a copy per port. Say which and why in the doc. Tier: Opus (design).
    criteria:
      - "The doc answers every item in What, with the options it passed over, and project/README or the stage's findings link to it"
      - "Each draft header passes `cc -std=c11 -Wall -Wextra -fsyntax-only` with a stub main.c that uses every function once, run and read back as output"
      - "A hand-written main.c for the CSV explorer (load a file, sort a column, page, print text) compiles against its draft header with `-fsyntax-only` and no cast or offset arithmetic"

  - title: "Paper dogfood: blind legs write main.c against the draft headers"
    ref: paper
    blockedBy: [design]
    labels: [tier-sonnet]
    desc: |
      Why: local ruling (CLAUDE.md, "Dogfood our own designs before locking them in"): the header is the thing a person reads, so fresh agents must use the draft before the generator is built. Their friction is feedback on the design (project/dogfooding.md); the size of the massage is a finding.

      What: blind legs (Sonnet plus one Haiku per task, never Opus; trial metrics on every leg) get only a draft header from scripts/export-draft/, the task text and a sample CSV or habit list, and write main.c. Tasks: the CSV explorer as a command-line tool (non-game) and the habit tracker run on two days (non-game, date and persist). Check mechanically: `-fsyntax-only` against the draft with a stub library, and a reviewer's read of the calls. Review each by hand. Then revise the headers and the design doc in place, marking each change as a block quote with the finding that caused it.

      Out of scope: any implementation; the real blind dogfood (the last leaf). Gang the changes into one combined run (memory: batch dogfood legs). Tier: Sonnet; the main thread runs the legs.
    criteria:
      - "A findings doc records each leg's model, check result, GUESS list, metrics (tokens in/out, wb calls, wall) and the header changes it caused, in project/"
      - "The draft headers and the design doc are revised in place, and every revision names its finding"

  - title: "bench-c: strippable budgets"
    ref: strip
    labels: [tier-qwen]
    desc: |
      Why: converge row 13 and opus 4.2: budgets are on in `wb` (parity with the page) and strippable in an export, as bench-wasm's `Strip::charges` already is for timing. A native tool with no runaway risk should not pay for per-step counting.

      What: `Options::budgets: Budgets::{Keep, Strip}` (Keep is today). Strip leaves out the steps and cells accounting: `Tick`, `Charge`, `Reserve`, `Hold`, `Settle` (func.rs, runtime.c's `rb_charge*`), and keeps everything the language means: checked arithmetic, bounds, `fail`/`trap` statements, out-of-memory as a trap, and the frame ceiling (decided here: `Enter`/`Leave` keep only the depth count, since a recursion past the stack is memory unsafety, not a budget; bench-wasm's strip drops `Enter` entirely, which is why this is stated). Documented: a stripped build never traps `steps` or `cells`, and its record says so (the record leaf reads `Emitted`'s new `budgets` field).

      Seams: crates/bench-c/src/{func,unit}.rs, c/runtime.c, tests/it/{forms,golden,corpus}.rs, README. Does not touch bench-export. Serves: epidemic and fm-synth (numeric, where counting is the cost); also a trapping Program so a kept trap still fires.
    criteria:
      - "A golden of a stripped small program has no Tick/Charge/Reserve code and one of Keep is unchanged, both checked in"
      - "Every program of the corpus that emits at Keep also emits stripped, warning-free under -Wall -Wextra -Werror, and agrees with Keep on value and state hash when it stays in budget, tested"
      - "A stripped program still traps divide-by-zero, an out-of-memory chunk and depth at the interpreter's frame counts, tested; a program that exhausts steps at Keep runs on to its value stripped, tested"
      - "FM `epiano` or the lens trace timed stripped against Keep, with the command and the load, recorded in the crate README"

  - title: "bench-export: the canonical state hash in C, bit-exact"
    ref: hash
    labels: [tier-sonnet]
    desc: |
      Why: the cross-host claim ("a native run's record replays in the page", opus 4.3) is a comparison of canonical state hashes, and the hash today is Rust: `bench_rt::binary::state_hash_with` over bench-lir's `LayoutReader`. A C build needs it with no Rust, and the parity leaf needs it to compare native to the interpreter.

      What: creates the crate crates/bench-export (library; workspace member; depends on bench-check, bench-ir, bench-lir, bench-c, bench-rt; builds on the host only, never for wasm) with module stubs for every later leaf (header, session, ports, host, platform, record, compose) so no later leaf edits lib.rs or Cargo.toml. In it: `desc.rs` turns a Program's state type (a `Checked` type plus its bench-lir `Shape`) into a static C table of type descriptors (kind, offset, size, children, names), and c/hash.c holds sha256 and a walker that reads a state where it lies in the run's memory and writes the canonical encoding (bench_rt binary.rs: `schema`, `encode_with`, the NaN fold, map and set order) straight into the digest.

      Already decided: same bytes as Rust, on every engine (converge agreement 7); a hash of a `Blob` is its size and 64-digit hash text (HOST.md `[host.blob]`). Out of scope: JSON (next leaf, same table). Serves: every Program with a state; test on photo-filter (Bytes, Blob) and habit-tracker (maps, optionals, unions) states, not only the founding ones. Risk: the table must be small for ESP32 (stage 5): `static const`, no heap.
    criteria:
      - "The C hash of a resident state equals `Resident::hash` for the states of the corpus and of 5,000 generated states of every type kind (maps, sets, boxes, NaNs, Blob), tested with the interpreter's memory handed to the C"
      - "c/hash.c compiles warning-free under -std=c11 -Wall -Wextra -Werror on clang (gcc if installed), with no allocation and no global, and sha256 matches the NIST vectors, tested"
      - "`cargo build --workspace` and the wasm build of the core are unaffected: nothing the page builds depends on bench-export, checked"

  - title: "bench-export: typed JSON in C, read and write a value by its type"
    ref: json
    blockedBy: [hash]
    labels: [tier-qwen]
    desc: |
      Why: three C-side features need a value as JSON by its type: the store file (`persist`, HOST.md `[host.persist]`: a JSON object, one key per field, shared with `wb run --store`), a record's inputs and its `host.store`/`host.date` entries, and what a person prints. One codec, one table (hash's), no second description of a type.

      What: c/json.c with `bj_write(desc, mem, out)` and `bj_read(desc, text, mem_alloc)` over the descriptor table, in bench-rt's JSON forms: `i64`/`u64` as strings past 2^53, floats `"inf"`, `"-inf"`, `"nan"`, a union by case name with the case's fields, a record by field names, a map as the Rust writes it, strings with the Rust's escapes; a value that does not read as the type is an error with a path, as N012 says. Settled design: the Rust side (bench_rt json, the codec's `from_json`) is the oracle; this leaf ports it and diffs against it.

      Out of scope: persist semantics (the host leaf). Serves: habit-tracker's state and a record with a union input. Tier: Qwen first (settled, mechanical, diffed against an oracle); Sonnet if it misses a criterion once.
    criteria:
      - "For 5,000 generated values of every type kind, write by C equals the Rust writer's text, and read of that text gives memory the hash leaf's C hash agrees with, tested"
      - "A text that does not read (wrong type, a number past the type, a missing field) gives the error path N012 gives, tested for each"
      - "Warning-free under -Wall -Wextra -Werror, no allocation outside the supplied allocator, no global"

  - title: "bench-export: the generated header"
    ref: header
    blockedBy: [paper, hash]
    labels: [tier-sonnet]
    desc: |
      Why: the header is the product a person touches; everything behind it is mechanical. It is the design leaf's revised draft made real, from any Program.

      What: `header.rs`: from a built Program (bench-check types, its hooks' signatures, bench-lir layout) the generated `<name>.h`: named structs for the state and each port record, C enums for enums, tagged structs for unions, `///` comments carried as doc comments, accessors (`static inline`, built from the layout's offsets: lists, strings, maps, optionals), the status enum and trap struct, and the prototypes of open/init/step/text/close and the port functions as the design doc fixes them (their bodies are the next leaves). Names keep their Bench spelling; a Bench name that is a C keyword or collides is renamed by one stated rule, tested. Refuses by name what has no C form (a closure union in `p` the exporter cannot embed, a type past a limit).

      Seams: crates/bench-export/src/header.rs and tests. Reads, does not change, bench-lir. Serves: explorer, habit-tracker, photo-filter, epidemic: golden headers for all four, checked in. Risk: a type reachable only through a recursive box.
    criteria:
      - "Goldens of the header for the four Programs are checked in, and each compiles under -std=c11 -Wall -Wextra -Werror with clang (gcc if installed) when included twice from one file with a stub main.c that touches every struct and accessor"
      - "Every Program of the stage 2 legs and the corpus that lowers has a header that compiles warning-free, tested"
      - "A Bench name that is a C keyword and two names that differ only by case-folding both give distinct, stable C names, tested"

  - title: "The C session: open, init, clock, step, text and close, with traps"
    ref: core
    blockedBy: [header]
    labels: [tier-sonnet]
    desc: |
      Why: `Resident` (bench-lir session.rs, 667 lines; its README "Resident sessions") has no C form, and this is the heart of "no Rust in it". Without it the header calls nothing.

      What: `session.rs` generates, and c/session.c supplies, the run object: memory (the caller's or an allocator), the homes of `p` (constant bytes embedded at export from the Rust codec) and the state, a hook call that copies the state home into the args area, calls the emitted entry (`Emitted.functions`), copies the `inout` state back and drops the old one, the trap record read as bench-c's README says (RB_TRAP_KIND first, else `x->why`), and the status and trap struct. `open` begins the run (`bench_begin`), `init` runs `init` (the `clock` hook gives the schedule hint), `step` runs one instant with `Time` and the seed's `Rng`, `text` runs the text hook and returns a string view, `close` frees. After a trap the run is discarded as the Rust session is (`CallError::Discarded`). Ports are the next leaf: this one handles Programs whose `step` has `Time`, `Rng` and params only.

      Already decided: no globals; a trap is a status, never an abort; the checker and bench-lir README fix what each hook's args mean. Seams: bench-export/src/session.rs, c/session.c; reads bench-c's `Emitted`. Serves: epidemic and fm-synth voice (a number Program with a state and no ports), and the lens trace. Risk: homes and drops are where a refcount slip hides: run the corpus with `-DBOUNDS` and sanitizers.
    criteria:
      - "For epidemic, the lens trace and the FM voice, 1,000 steps through the generated C give the same state hash after every step and the same text as the LIR interpreter, tested, at -O0 and -O1"
      - "A trap in step returns the status with the interpreter's kind, site and line, the run is discarded and `close` is still safe, tested"
      - "Two runs of one Program open in one process at once and do not touch each other, tested; no file-scope mutable object in the generated C (a grep test)"
      - "Live blocks after `close` equal those after `open` under -DBOUNDS (no leak), tested"

  - title: "Typed ports: events and values in, outputs and event outs back"
    ref: ports
    blockedBy: [core]
    labels: [tier-sonnet]
    desc: |
      Why: a Program is its ports: the CSV explorer's `step` takes `[File last 1]`, `[Act max 8]` and `[Query last 1]`, writes outputs and `text`. Without ports the header runs only closed numeric Programs.

      What: generated typed functions (the design doc names them) to give a record to an event input or a value to a value input at a stamp, to read each `out` field and what each event output pushed this instant. Event queues: MODULES.md `[port.*]` and `[decide.event-overflow]` fix `max`, `last <n>`, a case's own limit and what waits; keep the queue in the run, with a fixed capacity from the type (opus 4.4: "event queues with fixed capacities"). A value input holds from its stamp on. A name in a union is a case; a port per declared name takes the name as the argument. Writes go straight to memory by layout, as the Rust codec does; a record that does not fit its limit is refused with the interpreter's code, not truncated.

      Seams: bench-export/src/ports.rs, c/session.c additions (own functions, not edits of core's). Out of scope: `File`, `WallTime`, `persist`, `Save` (host leaf). Serves: habit-tracker (event inputs and a record Control), epidemic's params, a union-input Program from the corpus (not DMG).
    criteria:
      - "Scripted logs (events, values, params) of the stage 2 legs' Programs give the same state hash and text per instant through generated C as `wb bench play` on the tree engine, tested over 100 seeded logs"
      - "Past-`max` records wait and overflow exactly as the interpreter's run does, including a case's own limit, tested"
      - "A bad input (wrong type, a stamp not after the last) is refused with the code wb-run gives (N011, N012, N021), tested"

  - title: "Host calls in the C run: WallTime, persist, file blobs and Save"
    ref: host
    blockedBy: [ports, json]
    labels: [tier-sonnet]
    desc: |
      Why: the CSV explorer needs a file, the habit tracker the date and a store; these are stage 2's capabilities and the CLI platform's reason to exist (stage table). The run must treat them as the page does so records are portable.

      What: in the generated run and c/host.c, over the host table the design doc defines (Decision D1): a `WallTime` step parameter read from `host->now`, logged once at start and again only on drift (HOST.md `[host.date-log]`); `persist` fields: restore after `init` from `host->store_read` (a JSON object by field; a wrong shape is dropped with a note, N027), a `host.store` logged input, and writes coalesced after steps (cap 64 KiB of JSON, `[host.persist-size]`, nothing written over a value that was not read); a `.file` Control's `File` records with a `Blob` as `{size, hash}` through `host->blob_*` (`bench_blob_size/copy` become table calls; bench-c's `Emitted.platform` is what the unit needs), the accept and multiple rule (`[host.file-control]`) as a generated helper, the 128 MiB blob cap and the 256 MiB per record (N028); `Save` event outs surfaced to the caller as a typed request and its outcome fed back as the input HOST.md describes. `Decode`/`Encode` are refused at export by name.

      Out of scope: the CLI's real providers (platform leaf); the record writer. Serves: habit-tracker (date, persist), photo-filter (Bytes, Save), csv-explorer (file in). Risk: bench-c's platform functions are link-time and global by nature: the export must route them through the run, not a global.
    criteria:
      - "habit-tracker through generated C with a fixed clock and an in-memory host table gives the same state hashes as `wb run --store --now` across two simulated days, and the second open finds the first's values, tested"
      - "A persist field whose stored JSON is the wrong shape, a document past 64 KiB and a store never read each behave as `[host.persist-*]` says, tested"
      - "A file over the blob cap is refused whole with N028 and nothing is played; `accept` filtering matches wb-host's rule for 12 name/media cases, tested"
      - "The generated C has no global for the blob store or host (grep test) and two runs use two stores"

  - title: "The CLI platform: files, the clock, the store file and saves"
    ref: platform
    blockedBy: [header, json, hash]
    labels: [tier-sonnet]
    desc: |
      Why: stage 4's named deliverable ("argv, stdin, files, date, persist in a file"); the first of the per-place providers (stage 5's ESP32 is the second, so keep it one file per capability as fable's "how capabilities link" says).

      What: C source shipped inside `wb` as text and written beside the export, `c/platform_cli.c` and its header: a `wb_host` table filled for a POSIX terminal: blobs from files (read once, hashed with hash.c's sha256, held by hash, the caps of `[host.blob-cap]`), the clock (`time` and `localtime_r`'s zone offset, or a given instant as `wb run --now` takes), the store as one JSON file in `wb run --store`'s format (a missing file is empty, a non-object is refused and left as it is, writes atomic: a temp file and a rename), saves into a folder with `wb run --out`'s naming (`report-2.csv` for a second save of a name), and small argv, stdin-line and stdout helpers. No `main` here.

      Already decided: POSIX only (macOS and Linux; Windows later, opus 4.4 table); the store format is the page's and `wb run`'s, so a file moves between them (Decision D5). Seams: crates/bench-export/c/platform_cli.{c,h}; tests compile it alone and call it. Serves: the habit-tracker (store) and the explorer (file); a CSV fixture with a 5 MB file.
    criteria:
      - "A store written by the platform is read by `wb run --store` with the same value, and the reverse, tested for a Program with a map and an optional"
      - "Save naming and the temp-and-rename write match `wb run --out` for three same-name saves and a crash between write and rename (store unchanged), tested"
      - "Compiles warning-free under -std=c11 -Wall -Wextra -Werror (POSIX feature macro stated), and runs under the sanitizer suite, tested"

  - title: "Decision: how much of a composition stage 4 exports"
    ref: dec-compose
    labels: [decision, tier-ben]
    desc: |
      The converge says "the generated schedule for a fixed composition" (opus 4.3: wire order as calls, exact time as integer counters, queues with fixed capacities, params as constants). wb-run's composed run (`crates/wb-run/src/workbench/`, README "The composed run") crosses wires as JSON with renames, sets, frame conversions, delays and overflow policies, so the export is a second implementation of a real scheduler.

      Options: (a) a workbench of `.none` and `.demand` parts with every wire feature, ticking and audio clocks refused by name; (b) single Programs only in stage 4, compositions in a later stage; (c) all clocks including `.tick`. Recommendation in the doc "Decisions for Ben", D3. Waits on it: the compose leaf, and the dogfood's scope.

  - title: "The generated schedule for a fixed composition"
    ref: compose
    blockedBy: [dec-compose, ports, host]
    labels: [tier-sonnet]
    desc: |
      Why: the stage's third item. A workbench is parts on one time joined by wires; exporting only Programs would leave a composition unexportable, and the cross-host record must cover it.

      What (as D3 recommends, edit if Ben chooses otherwise): `compose.rs` reads the checked composition (`wb_workbench::compose`'s `Composed` record: `order`, wires with renames, sets, conversion paths, queue bounds, delays, overflow policies, params, sliders) and generates one `<workbench>_step(run, T)`: each part's run object, deliveries as typed copies (a renamed field, a constant set, a scale multiply along the planned frame path), exact time as integer numerator and denominator counters, an instant at 0 stepping every part in wire order, delayed and param wires delivered a millisecond later (README "When it crosses"), fixed-capacity queues with `.keepLast`/`.keepFirst`. A trap stops its part, not the workbench. Refused by name: a `.tick`, `.display` or audio part.

      Seams: bench-export/src/compose.rs (new C glue in its own file). Read first: wb-run's composed run, its README and tests/it/workbench*; do not copy the JSON crossing, replace it by typed copies the checker's S201 to S209 already proved exact. Serves: lens-bench, workbench-page/survey and camera (not DMG, fields or data). Risk: the second scheduler drifts from the first; the check is seeded logs against `wb play`.
    criteria:
      - "For lens-bench, survey and camera, 50 seeded logs each give the same per-instant part hashes through generated C as `wb play --hash-every step`, tested; a part that traps is named stopped in both"
      - "Delayed wire, param wire, rename, set, scale conversion and both overflow policies each have a small workbench fixture that agrees with `wb play`, tested"
      - "A workbench with a `.tick` part is refused with that part's name, tested"

  - title: "A native record that replays in the page"
    ref: record
    blockedBy: [host, platform, hash]
    labels: [tier-sonnet]
    desc: |
      Why: opus 4.3's claim: "the platform can write the run log, so a native run's record replays in the page: the cross-host guarantee, shown." Without a record, a native run proves nothing about the language.

      What: c/record.c writes a `wb-run-record` (`crates/wb-run/src/log.rs`: `RECORD_FORMAT`, inputs with exact `T` as `n/d`, `kind`, `name`, `value` as JSON by the type; `hashEvery`; hashes at checkpoints and the end; the seed): every outside input logged as it arrives, the `host.date` and `host.store` entries of HOST.md (`<part>.host.*` in a workbench), blobs by hash to base64 so the record is portable, each checked against its hash, and the canonical state hash at the same checkpoints the page uses (default `hashEvery` = checkpoints, `[wb-run]` README "Hashing at checkpoints"). It also records `budgets: stripped` where strip was on, since replay then can trap what native did not. The platform writes it to a file named on the command line; `<name>_record_*` entry points are in the header (design doc).

      Already decided (Decision D2): hashes are in the record, so the claim is a comparison. Serves: habit-tracker (store, date entries), csv-explorer (a blob), epidemic. Out of scope: reading a record back natively.
    criteria:
      - "A native run's record replays with exit 0 under `wb play --replay` on tree, wasm and c engines for the explorer (a picked 3,000-row file), the habit tracker (two days) and a plain numeric Program, tested"
      - "The same record loads and replays in the page core (the compiled core's replay entry, via a crates/wb-core or crates/wb-wasm node test), with the command recorded; a live page load in Brave or Chrome is the dogfood leaf's check"
      - "A record with one input's value changed, and one with one blob byte changed, are each refused by replay with the diverging instant or the hash mismatch named, tested"

  - title: "wb export c: the verb"
    ref: verb
    blockedBy: [core, ports, host, platform, strip]
    labels: [tier-sonnet]
    desc: |
      Why: the stage's name. This leaf is wiring, and it holds no decision: library plus thin executable (CLAUDE.md principles).

      What: `wb export c <file.bench> [--program <name>|--workbench <name>] [--out <dir>] [--budgets keep|strip] [--platform cli] [--build]` in crates/wb-cli (beside `run`, which main.rs special-cases because it needs what wb-commands, built for wasm, cannot reach): checks and builds the file, lowers, emits with bench-c, generates header and glue with bench-export, and writes the folder: `<name>.h`, `<name>.c`, `bench_math.c` and `bench_math.h`, `hash.c`, `json.c`, `platform_cli.*`, a `README` listing what to include and the one `cc` line (`-std=c11 -O1 -ffp-contract=off`, `-lm`; `-ffp-contract=off` is required: bench-c README). `--build` compiles to objects with bench-child's discovery and conformance check. Exit codes as `wb`'s. Refuses, naming the cause: a finding in the file, an import with no C (`EmitError::Import`), a refused type, `Decode`/`Encode`, a non-demand clock for a single Program the design doc does not cover. `wb export c --help` and a `wb help export` page (wb-commands help_pages.rs).

      Seams: crates/wb-cli/src/export.rs (new), main.rs dispatch, wb-commands help page and its coverage test (every verb has words). Serves: explorer (file in), photo-filter (Save), lens-bench (a workbench, if compose has landed; else the refusal tested).
    criteria:
      - "`wb export c examples/csv-explorer/program.bench --out <dir>` writes a folder that builds with the printed `cc` line under clang with no warnings and no `-I` beyond the folder, tested in wb-cli's tests"
      - "Each refusal named above has a test that checks its message names the cause, and a file with a finding exits 1 with the findings"
      - "`wb export c --help` and `wb help export` exist and the help coverage test passes"

  - title: "The export's parity bar, on clang, gcc and x86-64"
    ref: parity
    blockedBy: [verb, record, compose]
    labels: [tier-sonnet]
    desc: |
      Why: stage 3's bar was "parity on clang and gcc, arm64 and x86-64"; the export is a second build of the same C and holds the same bar, plus the claims this stage adds (warning-free, no globals).

      What: one harness over a corpus: for each Program in the stage 2 legs, the stage 3 dogfood, the gallery and the compositions, run `wb export c`, build under `-Wall -Wextra -Werror -std=c11`, drive with seeded logs through a tiny generic main (the harness's, in tests, reading the `wb-run-log` JSON via json.c), and compare per-instant hashes and text to `wb play`. Build flavors: clang -O0 and -O1, `-DBOUNDS`, sanitizers, strip on and off (a Program that stays in budget agrees), clang `-arch x86_64` under Rosetta (`WB_CC`), gcc where installed (this machine has none: say so and leave it to the release's Actions run). The `lower_corpus` bridge count stays 0.

      Serves: includes non-founding corpus members by name: habit-tracker, photo-filter, epidemic, lens-bench, survey. Slow samples go `#[ignore = "prerelease"]` (CLAUDE.md); `npm test`/the gate stay under budget (timed tests named `timed_*`).
    criteria:
      - "Every corpus Program that lowers exports, builds warning-free on clang arm64 and x86-64 (Rosetta), and agrees with `wb play` on every hash of 20 seeded logs, tested; the commands are in the crate README"
      - "A mutation (a changed constant in the emitted C) makes the harness fail, tested"
      - "The generated C of all corpus Programs has no file-scope mutable object, by a grep test"

  - title: "A guide topic for exporting to C"
    ref: guide
    blockedBy: [verb]
    labels: [tier-sonnet]
    desc: |
      Why: stage 3's dogfood found the shipped guide never named `--engine` or `WB_C_CACHE` (K1, K3); a feature no page names does not get used. An agent asked for "a command-line tool" has to find `wb export c`.

      What: guide/topics/export.md in the style of batch.md and host.md (placeholders not examples: memory), wired into the guide's topic list and SETUP.md's reading list only where the guide's own README says to; the facts a model cannot guess: the verb and its folder, the one `cc` line, that the header is the API, the budgets switch, `--now`/`--store` parity with `wb run`, what is refused. It does not list what `wb help export` lists. Guide editors read guide/README.md first. Tier: Sonnet.
    criteria:
      - "The guide builds and its checks pass (`npm test`), the topic is in the assembled guide, and no line of it names a founding example's set as a floor"
      - "A blind Haiku leg asked for 'a command-line tool from this Program' with the guide only (no flags in the task) runs `wb export c` unprompted, recorded in the dogfood's findings"

  - title: "Stage 4 dogfood: the CSV explorer as a command-line tool, written from the header alone"
    ref: dogfood
    blockedBy: [parity, guide]
    labels: [tier-sonnet]
    desc: |
      Why: the stage's definition of done (stage table; dogfooding.md): a blind leg with a non-game task, Sonnet plus a Haiku, trial metrics on every leg.

      What: blind legs in scripts/guide-trial (a `.native` task marker and LEG-NOTE-native.md as stage 3 added `.headless`; tasks/csvx.md and tasks/habit-cli.md, plain, no syntax). A (Sonnet) and B (Haiku, required) get only the folder `wb export c examples/csv-explorer/program.bench` wrote, with the Program's source hidden: the generated header, the library built from the rest, the one `cc` line, a 3,000-row sample CSV (stage 2's legs) and the task; they write main.c: load a file, sort a column, filter, page, print the summaries. C (Sonnet) and D (Haiku): the habit tracker as `habit add|done|list` with `--store` and `--now`, run on two days. E (Haiku, guide only, no flags in the task) tests discovery. Optional F: Qwen4 via pi on csvx. Never Opus. check.sh compiles main.c with -Wall -Wextra -Werror and compares its output to `wb run`'s `text` for the same actions. Metrics per leg: tokens in/out, wb calls errored/ok, wall (`scripts/guide-trial/tally.sh`). Run all legs against one build and rerun once with the combined fixes. Read guesses as friction in our docs, not a spec (project/dogfooding.md); review output by hand; the size of any massage is a finding.

      Write the findings doc under project/ (model, check, GUESS list, metrics, design changes) and mark the stage's criteria. Neither task is a founding example.
    criteria:
      - "Each leg's main.c compiles warning-free against the header with no edit by us, runs on the 3,000-row file, and its output equals the `text` of `wb run` playing the same actions, checked by a script"
      - "A native record from a leg's run replays with exit 0 under `wb play --replay` on tree and c, and loads in the page (Brave or Chrome counts) with a screenshot or console check"
      - "A findings doc records each leg's model, check result, GUESS list, metrics (tokens, wb calls, wall) and what the design should change; each finding is filed or answered"
      - "The compose, record and strip claims of the stage each have a passing check named in the doc (a composition record replayed, budgets stripped run timed)"
```

## 3. Read as its builder: what each leaf left to guess, and the fix

A capable agent with fresh context, the leaf, the repo and no planning conversation. "Fixed" means the description above now says it; "open" means a decision.

| Leaf | Builder would have had to guess | Result |
|---|---|---|
| design | which Programs to draw; whether the header may leak the layout; where the host table is | Fixed: three named Programs, the leak question stated as a Risk, D1 named with a default. |
| paper | what the legs may see; what "pass" is | Fixed: header only, mechanical check plus hand review, changes marked in place. |
| strip | whether depth stays; how bench-wasm's strip maps | Fixed: depth stays, stated against bench-wasm's behavior; which statements are stripped listed. |
| hash | where the crate begins; what "same bytes" is compared to | Fixed: this leaf creates the crate and every module stub; the oracle is `Resident::hash`. |
| json | which forms (i64, floats, unions) | Fixed: bench-rt's forms listed; Rust is the oracle. |
| header | the rename rule; what is refused | Fixed: one stated rule is a criterion; refusals by name. The rule itself is the builder's call and is tested. |
| core | how `p` gets into C; trap reading | Fixed: embedded bytes by the Rust codec at export; trap order from bench-c README. Ports excluded. |
| ports | queue capacity; overflow rules | Fixed: points at MODULES.md rules and the interpreter as the oracle. |
| host | the host table's shape; persist details | Fixed by the design leaf (D1); HOST.md rules cited by id. Depends on the design doc being read. |
| platform | store format; save naming; POSIX scope | Fixed: `wb run`'s formats, POSIX only. |
| compose | the clock scope; delivery timing | Open until `dec-compose`; default written in, flagged "edit if Ben chooses otherwise". |
| record | whether hashes are in | Fixed by D2's default; if Ben picks log-only the criteria shrink. |
| verb | where it lives; what the folder holds | Fixed: wb-cli beside `run`, the file list and the flags. |
| parity | how a "generic main" reads logs | Fixed: the harness's main uses json.c; seeded log format named. |
| guide | what the topic may say | Fixed: only the non-guessable (memory: docs only non-guessable). |
| dogfood | the legs and what they see | Fixed in section 5. |

Two things a builder cannot know from the leaves and must read: `project/agents/delegation.md` (the integrator's) and bench-lir's README "Resident sessions" (core, ports, host name it).

## 4. Decisions for Ben

Each was resolved by default in the leaves so work does not stop; Ben overrules by editing the leaf.

- **D1. The host interface in C.** (a) A `wb_host` table of function pointers the caller owns, passed to `open`, defaults shipped as C source (fable's); (b) link-time functions the platform defines (what `bench_blob_size` is today); (c) compile-time `-D` selection of one provider. **Recommend (a):** no globals means two runs with two stores in one process, and a test can fill the table. Pick (b) if the ESP32 stage prefers code size and no indirection over testability; (c) if a build never needs two providers.
- **D2. What a native record carries.** (a) the log and canonical hashes at checkpoints and the end (needs the C hash, which the parity leaf needs anyway); (b) the log only, replayed and hashed elsewhere. **Recommend (a):** the claim "replays in the page" is a hash comparison, and without it a native run proves nothing. (b) if cutting the stage short; the hash leaf is still built for parity.
- **D3. How much composition.** (a) `.none` and `.demand` parts, every wire feature, ticking and audio refused by name; (b) single Programs only now; (c) all clocks. **Recommend (a):** the stage text says "fixed composition", the platform is the clock-none/demand case, and a tick clock needs a real-time platform (stages 6, 7). (b) if the CSV tool is all that matters this month; it removes the compose leaf and its decision leaf and loses a parity corpus. (c) never in this stage.
- **D4. Stripped depth** (decided here, tell Ben): the frame ceiling stays on under `--budgets strip`, since recursion past the C stack is a crash, not a budget. Passed over: stripping it as bench-wasm does (the wasm engine traps on its own stack; C does not).
- **D5. The store's format.** (a) the page's and `wb run --store`'s JSON, so a file moves between hosts; (b) a C-native binary. **Recommend (a):** it is the cross-host story. (b) only for a platform with no room for JSON (an ESP32 one may choose its own provider later).
- **D6. A shipped `main`.** (a) none: the folder is a library and the dogfood's main is the person's; (b) a generic driver speaking `wb run`'s verb grammar from stdin, so `./tool < script.wbrun` equals `wb run`. **Recommend (a):** (b) copies wb-verbs into C. File (b) in `project/backlog.md` with "un-park when a native tool must be scripted by an agent".

## 5. The dogfood leaf in detail

**Task.** A command-line tool from the CSV explorer (`examples/csv-explorer`, non-game): `csvx <file> [--sort <column>] [--filter <text>] [--page <n>]` prints the table page and the column summaries; and the habit tracker as `habit add|done|list` with `--store <file>` and `--now <iso>`, run twice. Neither is a founding example.

**What a blind leg gets.** The folder `wb export c` wrote, with the implementation hidden: the generated header (`explorer.h`), the compiled library (`libexplorer.a`, with the platform), the single `cc` line, a 3,000-row sample CSV (from stage 2's legs) and a task text with no syntax and no mention of the structure. No source of the Program, no `bench/` docs, no `wb` on the path except `wb run` for the leg to compare its own output with (as stage 3's legs had `wb`, as a stated tool; the leg may use `wb run`'s text as the answer to check). The harness is `scripts/guide-trial` with a new arm: `LEG-NOTE-native.md`, a `.native` task marker as stage 3 used `.headless`, and a `check.sh` that compiles the leg's main.c against the header with `-Wall -Wextra -Werror` and runs it on the sample, and compares to the `text` of the same actions under `wb run`. `tasks/csvx.md` and `tasks/habit-cli.md` are the new task files.

**Legs.** A: Sonnet, csvx. B: Haiku, csvx (required: the stage's weakest-model check). C: Sonnet, habit-cli. D: Haiku, habit-cli. E: Haiku, with the guide only and the task "make a command-line tool of this Program", no flags (the discovery check of the guide leaf). Optional F: Qwen4 via pi on csvx (pi is pre-authorized; settled-design check on a small model). Never Opus. Metrics on every leg: tokens in/out, `wb` calls errored/ok, wall (`scripts/guide-trial/tally.sh`), plus the number of header lookups the leg makes. Gang changes: all legs run against one build, then fixes land in one combined rerun with per-component feedback (memory: batch dogfood legs).

**What we read.** Guesses are friction in our context, not a spec (read-blind-legs-as-design-research): list every call the leg guessed and the header line that misled; diverge on enabling it, then converge. Results: `~/wb-trials/2026-12-1x-stage4/` and a findings doc `project/2026-12-xx-stage-4-dogfood-findings.md`.

## 6. The roster

Surface = files a leaf owns; two leaves that share a file are serial. READMEs get an append-only section per leaf: the integrator resolves those, which is not a code conflict.

| Leaf | Owns | Blocked by | Tier and size |
|---|---|---|---|
| `design` | project/2026-12-12-c-export-design.md, scripts/export-draft/ | none | Opus; design, fits |
| `strip` | crates/bench-c/{src/func,src/unit}.rs, c/runtime.c, tests/it/{forms,golden,corpus}.rs | none | **Qwen first**, Sonnet fallback; small, fits |
| `hash` | new crates/bench-export (Cargo.toml, lib.rs and all module stubs), src/desc.rs, c/hash.c; workspace Cargo.toml | none | Sonnet; fits, tight (a new crate, a C port, two oracles) |
| `paper` | scripts/export-draft/, a findings doc | design | Sonnet orchestrated by the main thread; small |
| `json` | c/json.c; src/desc.rs (additions) | hash | **Qwen first**, Sonnet fallback; fits |
| `header` | src/header.rs, tests/golden | paper, hash | Sonnet; fits, tight |
| `platform` | c/platform_cli.{c,h} | header, json, hash | Sonnet; fits |
| `core` | src/session.rs, c/session.c | header | Sonnet; **may not fit** one context: if `Resident`'s logic runs long, `job split` at "ports written" and "drop and discard" |
| `ports` | src/ports.rs, c/ports.c | core | Sonnet; fits |
| `host` | src/host.rs, c/host.c | ports, json | Sonnet; **may not fit**: split persist from file and Save if the first half takes 25% |
| `dec-compose` | none | none | Ben |
| `compose` | src/compose.rs, c/compose.c | dec-compose, ports, host | Sonnet; fits, high risk |
| `record` | src/record.rs, c/record.c | host, platform, hash | Sonnet; fits |
| `verb` | crates/wb-cli/src/export.rs, main.rs, wb-commands help | core, ports, host, platform, strip | Sonnet; fits |
| `parity` | crates/bench-export/tests | verb, record, compose | Sonnet; fits |
| `guide` | guide/topics/export.md, SETUP | verb | Sonnet; small |
| `dogfood` | scripts/guide-trial (tasks, notes), a findings doc | parity, guide | Sonnet legs; the main thread reads |

**Waves.** (1) `design`, `strip` and `hash` run in parallel: disjoint files. (2) `paper` after `design`; `json` after `hash`; in parallel with each other. (3) `header` after `paper` and `hash`; `platform` once `header` and `json` have landed, alongside `core`; both read the header's host table and write distinct C files. (4) `ports` after `core`; `host` after `ports`; `compose` after `host` (and D3) in parallel with `record` after `host` and `platform`. (5) `verb`, then `parity`, `guide`, `dogfood`. The critical path is `design` to `paper` to `header` to `core` to `ports` to `host` to `record` to `verb` to `parity` to `dogfood`: ten leaves, so the stage is serial at the center whatever else runs beside it.

**Qwen (settled design only).** `strip` (the rule is stated; goldens guard it) and `json` (the Rust writer is the oracle and the test diffs against it). Not `hash` (a new crate and two codecs to find), not anything that reads `Resident`, not the verb. Qwen reports at handoff (memory: Qwen delegation default); a missed criterion is re-briefed to Sonnet, not retried.

**Review** (review.md): batch one review after `host` (the C session, ports and host are the exported semantics) and one before the dogfood; a stage this size earns both.

## 7. What a reader should check first

The two highest risks: `core`'s fit in one agent, and `compose`'s drift against the Rust scheduler. If `core` splits, `ports` and `host` still wait on both halves. If `dec-compose` is (b), drop `compose`, remove it from `parity`'s blockedBy and from the dogfood's last criterion.
