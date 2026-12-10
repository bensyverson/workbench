# Stage 2 plan: the host contract with file in, date and persist (2026-12-09)

Leaf `gcKeom`, session 86, main thread. Details stage 2 (`wBHoUS`) of Chapter 2 from [the converge](2026-12-08-chapter-2-converge.md) (read it first: its agreements, picks and Ben's rulings bind every leaf here), [the paper dogfood](2026-12-09-host-paper-dogfood-findings.md) (its eight changes) and [the artifact host probe](2026-12-09-artifact-host-probe-findings.md). The draft the legs wrote against is `scripts/host-draft/` (HOST.md, host.bench, RUN-VERBS.md); it becomes the spec in the first leaf.

> Imported 2026-12-09 under `wBHoUS`; the tracker is the plan from then on (`job show <id>`), not the YAML below.

## What stage 2 ships

A person's own file, anything about today, and values kept between visits, on every place (the page in a browser, the page in a Claude artifact, headless `wb run`), each with a simulator so an agent tests it headless: the `host` package (built in, as `view` is), the capability set derived by use, refusal up front, `Blob` and portable records, the `.file` Control with `pick` and `drop`, `WallTime`, `persist` fields, the `Save` effect with its outcome, `wb run`'s host verbs, the artifact declaration computed from the set, and the `date`, `csv`, `json` and `png` packages written in Bench.

## Decisions made here (main thread, session 86)

Each is restated in the leaves it binds.

1. **No picture decode or encode effect in stage 2.** The draft's `Decode`/`Encode` (`host.image`) and the paper dogfood's change 5 (pixels answered as a `Blob`) move to stage 6, whose dogfood is "a photo filter on a picked image" (converge, the stages table). Why: the browser decodes JPEG but headless `wb run` cannot without a dependency or a decoder of our own, and converge row 14 already picked a `png` decoder written in Bench as a kit package. So stage 2 ships that `png` package (decode and encode), and stage 2's photo filter takes a picked PNG through it. JPEG waits for the host call at stage 6. The alternative passed over: a browser-only `Decode` refused headless, which would leave an agent unable to test the Program it writes.
2. **The text calls `lower` and `upper` stay out** (stage 5, with the open risk on regex and Unicode headless). The paper dogfood's change 7 (case mapping as a core function from a fixed table) is weighed there.
3. **`.file` takes no `max`** (the paper dogfood's change 1, (c) plus (d)): a `Blob` makes a large file free to hold until read, and the Program checks `size` itself in its own words. `accept` stays as the picker's filter; a dropped file `accept` refuses is not played, and the page says why beside the Control.
4. **An outcome is routed by the port its request left on** (change 6): each request port has its own outcome input, and the docs say to make two requests on one port differ by a field the Program owns when it must tell their answers apart. No ids (converge row 4).
5. **The hex format**: `{<n>:x}` and `{<n>:X}` print an integer in lower- or upper-case hexadecimal, and `{<n>:0<w>x}` pads with zeros to at least `<w>` digits (`<w>` 1 to 16). A negative value prints its two's complement at its type's width (`{-1:x}` of an `int` is `ffffffff`), as C's `%x` and Rust's `{:x}` do: machine code wants the bits. No prefix (write `0x{<n>:02X}`). A float is refused with a tip. Lands with the A010 tip (change 2) as one small language leaf.
6. **The step budget figure** (change 4): the documented figure is the default a hook call already gets, 10,000,000 steps, 10,000,000 cells and depth 372 (`bench_rt::Budget::default`), with a sentence that the frame's wall time, not the step count, is the limit a per-frame Program meets first, and where to read the per-engine speed. Docs only.
7. **Where the store lives, per place**: headless, `--store <file>` (JSON, one key per field); in a Claude artifact, the `db` capability under the person's own path, written after the state settles (about 300 ms a round trip, the probe), never per step; in a plain page opened from a file or a server, the browser's own storage. A `persist` value has a size the checker can bound (its type's `max`es), refused at check time past a cap the leaf sets well under the artifact's document limit (between 137 KB and 956 KB of JSON, the probe).
8. **`wb run`'s two general verbs** (change 8, the two that serve every leg): `control name=<c> <field>=<value> …` plays a `.record` Control's fields, and `expect state=<path> value=<v>` compares a state field. The host verbs (`pick`, `drop`, `now`, `respond`, `deny`, `--store`, `--out`, `--now`, `--deny`, `expect store=|effect=|saved=`) ship with the capability each serves (converge agreement 3: no capability without its simulator).

## The order

The spec leaf goes first and pre-carves `bench/HOST.md`, so the builders flip their own sections and do not collide. The host core (the capability set, places, refusal, the declaration) goes next, because every capability registers with it. Then the four capability leaves run in parallel (they share `wb-run`, the page and `bench-check`, in different places). The packages, the two-verbs leaf, the small language leaf and the doc pass need nothing and run any time; the last three are settled design for Qwen (memory: settled-design leaves try Qwen first). The dogfood closes the stage.

```yaml
tasks:
  - title: "The host spec: bench/HOST.md from the draft, with the paper dogfood's changes"
    ref: spec
    desc: |
      Why: stage 2's builders need one spec to build to, and four of them will edit it at once. Moving the draft into bench/ first, with every section marked "not built" until its leaf lands, pre-carves the file so each builder flips its own section.

      What: `bench/HOST.md`, the spec of the built-in `host` package, from `scripts/host-draft/HOST.md`, `host.bench` and `RUN-VERBS.md`, with the changes of project/2026-12-09-stage-2-host-contract-plan.md ("Decisions made here"): no `max` on `.file` (decision 3); `use host { asBytes, window, asText }` shown in [host.blob-read]; outcome routing by port, with the docs' advice on two equal requests (decision 4); `Decode`, `Encode`, `Picture` and `host.image` cut (stage 6, decision 1) and `lower`/`upper` cut (stage 5, decision 2), each leaving one line that says where it went; the persist size cap and where the store lives per place (decision 7); the sections the core now owns pointing at their homes instead of restating them (`Bytes` and `i64` are in bench/LANGUAGE.md, the `image` node in bench/VIEWS.md once PicRC4 lands); the run verbs as a section of HOST.md, with decision 8's two general verbs left to their own leaf. The draft's `HD<nn>` codes become real diagnostic codes in the registry where the checker's codes live (crates/wb-base's registry and the help codes text; read bench/README.md for where codes are listed), each rule naming its code. Each section carries a marker such as "Not built yet: leaf <id>" that its builder removes. bench/README.md and bench/GLOSSARY.md gain the entries a new spec file needs (Blob, WallTime, persist, capability, place, effect, outcome). `scripts/host-draft/README.md` says the draft is superseded by bench/HOST.md.

      Already decided: by use, never declared (Ben, converge "Ben's rulings" 1); persist fields (ruling 7); four kinds, simulators per capability, no affine types, failures as values (converge agreements 2 to 6). The legs' friction is in project/2026-12-09-host-paper-dogfood-findings.md; read it before rewording a rule they stumbled on.

      Out of scope: any code. Seams: the builders of the other stage 2 leaves edit their own sections afterward.
    criteria:
      - "bench/HOST.md exists with every rule id of the draft kept or its cut stated, each unbuilt section marked with its leaf, reviewed by the main thread before the builders start"
      - "Every refusal the spec states has a registered diagnostic code, and `wb help codes` (or its source text) lists them"

  - title: "The host core: capabilities found by use, places, refusal up front, and the artifact declaration from the set"
    ref: core
    blockedBy: [spec]
    desc: |
      Why: every capability registers here. A Program never declares the host (Ben's ruling 1, converge); the kit derives the set from what the Program uses and each place compares it with what it offers before the run starts.

      What: a library (the converge names it wb-host; a new crate is the expected shape, a library with the page, `wb` and the run as thin consumers) holding the capability enum, the set a checked Program uses (found from a type in `step`'s parameters, a Control kind, a `persist` field, an event output of a request type: the four capability leaves each add their own finder here), what each place offers, and the up-front decision of bench/HOST.md [host.refuse-up-front] (a missing call refuses the run; a missing input or effect gets a "Run anyway" card in the page and its offline behavior). `wb check` prints `uses: <capability>, …`. The artifact declaration becomes one function of the set, growing v1's 8vGG9N function (today it declares `downloads` and `sample` over a fixed set; find it from leaf 8vGG9N's commit and guide/places/artifact.md) rather than a second one. The headless place's simulator settings (the defaults in [host.headless], `--deny`) live here so `wb run` and tests share them.

      Build it against a capability the core can test before the others land: a test-only capability, or `host.date` stubbed, so the leaf's tests do not wait on the other leaves. Leave a seam each capability leaf fills: its finder, its place-matrix row, its simulator.

      Serves more than the founding examples: the habit tracker and CSV explorer (non-game) are the first users, not DMG.

      Out of scope: each capability's own behavior (the four leaves after this one). Risks: the set must be found from a checked Program on every engine's build path, including a workbench of several parts (bench/WORKBENCH.md): a part's capabilities belong to the workbench.
    criteria:
      - "`wb check` on a Program prints its capability set, tested for a Program with none, one, and a workbench whose two parts use different capabilities"
      - "A place lacking a call refuses the run with the capability named; lacking an input or effect, the page shows Run anyway (screenshot) and headless follows --deny, each tested"
      - "The artifact declaration is computed from the set by the function 8vGG9N built, tested over at least three sets"

  - title: "File in: Blob, portable records, the .file Control and the pick and drop gestures, in the page and headless"
    ref: file
    blockedBy: [core]
    desc: |
      Why: a person's own file is the first real capability (converge agreement 10) and the CSV explorer, the photo filter and CHIP-8 with a picked ROM all need it.

      What: bench/HOST.md [host.blob], [host.blob-read], [host.file-control], [host.gestures]: the `Blob` resource (an immutable handle, `==` by hash, a state that holds one hashes its 32-byte digest, code never makes one) with `asBytes`, `window`, `asText` and `size` on every engine (tree, IR, LIR interpreter, compiled wasm, and the page core); the `File` record; the `.file(accept:, multiple:)` Control (no `max`: decision 3 of the stage 2 plan) and its generated row; `pick` and `drop` from the `view` package; the page's file input and drop (the probe found both work in Safari and Chromium, in and out of an artifact, 22 MB in about 14 ms); a refused drop shown beside the Control. A record of a run that took a file is portable: every blob it holds is stored with it, so a replay on another machine and another engine reaches the same hashes (converge agreement 7). Headless: the `pick` and `drop` verbs (HOST.md's run verbs section).

      Seams: the host core's finder and simulator seams; wb-run's record and replay; the page's run job (issue Bh1ydX carries package files as text through the run job and bundle: a picked file is a different path, but read it, and fix it here if the same carrier is in the way); bench/VIEWS.md for the gestures. Blob reads in a C build are a C platform function later (stage 3 and 4), so keep them a narrow host interface, not a bench-rt Rust call threaded through the LIR.

      Out of scope: decoding pictures (the `png` package leaf; JPEG is stage 6).
    criteria:
      - "A Program that sums a picked file's bytes gives the same result and the same state hashes on the tree, IR and compiled engines and in the page core, tested"
      - "A record of a run with a picked file replays on another engine from the record alone (blobs stored), tested"
      - "In the page, a file picked and a file dropped both play, and a drop refused by accept says why (screenshots, Safari and Chrome)"

  - title: "WallTime: the wall clock found by type, logged once and on drift, with now and --now headless"
    ref: date
    blockedBy: [core]
    desc: |
      Why: anything about today (the habit tracker's streak, a date on a report) needs the wall clock, and a replay a year later must see the same one.

      What: bench/HOST.md [host.date] and [host.date-log]: a `WallTime` parameter of `step` (at most one, never `inout`), `epochMs` an `i64`, `offsetMinutes`, `localMs` and `localDay`; the run logs the clock once at the start and again only on drift past a second (converge row 8); the page reads the browser's clock and zone; headless defaults to 2026-01-01T12:00:00Z advancing with T, `now at=` and `--now` move it. `i64` landed in 0a1ace23.

      Out of scope: calendar math (the `date` package leaf, built on `localDay`).
    criteria:
      - "A replay of a record taken with a moving clock sees the same WallTime at every step, with one log entry per run plus drift entries, tested"
      - "`now` and `--now` headless, and the page's clock and zone, each give the expected localDay, tested (the page by its core test)"

  - title: "persist: state fields kept between visits, in a file headless, in the artifact's db, in the browser's storage"
    ref: persist
    blockedBy: [core]
    desc: |
      Why: preferences and progress kept between visits ("like UserDefaults", Ben's ruling 7); the habit tracker reopened the next day is the stage's headline dogfood.

      What: bench/HOST.md [host.persist] and [host.persist-rewind]: `persist <field>: <T> = <default>` on the state record's own fields; plain data only; restored after `init` as a logged input; written from the live end when changed, coalesced; a scrub writes nothing; a branch keeps its own values; a stored value of another shape is dropped with a note. Places (decision 7 of the stage 2 plan): `--store <file>` headless; the artifact's `db` capability under the person's path, written after the state settles (about 300 ms a round trip; a document is refused somewhere between 137 KB and 956 KB of JSON, the probe), so a persist value's size is bounded by its type and refused at check time past a cap you set and state in HOST.md; the browser's own storage on a plain page. The declaration function (host core leaf) adds `db` when the set has `host.store`.

      Seams: bench-check for the rules and codes the spec leaf registered; wb-run's start and live end; the page's place detection (guide/places/artifact.md says how a page knows it is in an artifact). Risks: a persist field changes the run's start, which the record and the replay must both see; test a rewind and a branch.
    criteria:
      - "`wb run --store <file>` twice with a later --now reopens the habit tracker with its kept values, tested"
      - "A scrub back writes nothing and a resumed branch writes its own values, tested"
      - "In an artifact, a persist value survives a reload (screenshot or the probe's db read), and a value past the cap is refused at check time"

  - title: "Save: the first effect, its outcome by port, and respond and deny headless"
    ref: save
    blockedBy: [core]
    desc: |
      Why: file out (a report, an edited picture, a saved game) and the effect kind's skeleton, which later effects (stage 5 to 8) reuse.

      What: bench/HOST.md [host.effect], [host.effect-when], [host.outcome], [host.outcome-port], [host.outcome-needed], [host.refused], [host.save]: a step pushes `Save { name, media, bytes }` on an event output; the host performs it after the instant commits, in push order, never on replay, never undone by a rewind; the outcome (`Saved`: done, refused, failed) arrives on its port's outcome input at a later instant, carrying the request (decision 4: routed by the port). Places: the artifact's `downloads` capability (it asks the person each time; the probe measured 2 to 3 s with the click), a plain page's download, headless `--out <dir>` (listed, not written, without it), `respond` and `deny`, and `expect effect=` and `expect saved=`.

      Seams: the host core; wb-run's instant commit and replay; MODULES.md [port.event-out]. Build the effect kind generally enough that a second request type is a table row, not a second path, but build only `Save`.
    criteria:
      - "A step that saves then traps performs nothing; a replay performs nothing; a rewind leaves the saved file, each tested"
      - "headless --out writes the file, respond and deny give each outcome, and the page saves through downloads in an artifact (screenshot)"

  - title: "wb run: play a .record Control's fields, and expect a state field"
    ref: verbs
    desc: |
      Why: all four paper legs could not test their Program with `wb run`: no form plays a `.record` Control's fields, and no `expect` reads a state field (project/2026-12-09-host-paper-dogfood-findings.md, item 8). Settled design: a Qwen leaf.

      What: `control name=<c> <field>=<value> …` plays a `.record` Control with those fields (a field left out takes the record's default, or is an error when it has none); `expect state=<path> value=<v>` compares the state at a key path (`<field>`, `<record>.<field>`, `<list>[<i>]`) printed as Bench text, with today's comparators (`has=`, `above=`, …). Update `wb run --help`, the verbs' docs (crates/wb-verbs/README.md, and guide/ where it lists verbs), and the book's `wb:` links if they share the grammar (wb-verbs serves the book, headless, the live page and the agent: one command set).

      Seams: crates/wb-verbs (the grammar), crates/wb-run (playing a record, reading state). Extend the existing `control` and `expect` parsing; add no second parser. Check the callers of any function you change.
    criteria:
      - "A test plays a .record Control by fields headless and reads the result with expect state=, including an error for an unknown field"

  - title: "Hex in strings and an A010 tip that names the import"
    ref: lang
    desc: |
      Why: the paper dogfood's CHIP-8 leg wanted hex (machine code is hex) and could only print decimal; its other error was A010 on `asBytes`, a function of a package the file already used but had not imported (findings items 2 and 9). Settled design: a Qwen leaf.

      What (decision 5 of project/2026-12-09-stage-2-host-contract-plan.md, settled): `{<n>:x}` and `{<n>:X}` print an integer in lower- or upper-case hexadecimal; `{<n>:0<w>x}` and `{<n>:0<w>X}` pad with zeros to at least `<w>` digits, `<w>` from 1 to 16; a negative value prints its two's complement at its type's width (`{-1:x}` of an `int` is `ffffffff`, of an `i64` sixteen `f`s); no prefix; a float is refused with a tip, as other bad formats are (find the code bench-check gives a bad format, E012 or its neighbor). Every engine prints the same: the tree walker, the IR interpreter, the LIR's string functions (crates/bench-lir/src/lower/str_fn.rs) and so compiled wasm; one parity test across them. bench/LANGUAGE.md gains `[str.hex]` beside `[str.fixed]` and `[str.commas]`.

      And: when A010 reports a name not in scope that a package the file already `use`s exports, its tip names the import (`use <package> { <name> }`). The view package and every kit package count.

      Seams: bench-syntax (the format spec), bench-check, bench-eval, bench-ir interp, bench-lir str_fn. Read crates/<crate>/README.md and its Traps first.
    criteria:
      - "A parity test prints hex of int, u8, u32, i64 and u64 values, negative ones and padded widths identically on the tree, IR and compiled engines"
      - "A010 on a name exported by a used package carries the import in its tip, tested; a name no package exports keeps today's tip"

  - title: "Page gaps and the budget figure: one doc pass over the kit's pages"
    ref: docs
    desc: |
      Why: the paper dogfood's legs guessed at things the pages could have said (project/2026-12-09-host-paper-dogfood-findings.md, item 9, and item 4). Each is a docs fix. Settled: a Qwen leaf.

      What: in bench/LANGUAGE.md, bench/VIEWS.md and bench/MODULES.md (and guide/ where it teaches the same thing): whether `.record` takes parentheses (read the checker to answer it, then say so with a placeholder snippet); `<b>[<i>] = <v>` as the byte write on `Bytes`; that a `let` copy of a narrowed optional is not narrowed (A048) and what to write instead; `\u` escapes in strings; removing a list item by index; a hook and an imported node that share the name `text`; one whole one-file Program, written with placeholders (memory: placeholders, not examples); and the step budget (decision 6 of project/2026-12-09-stage-2-host-contract-plan.md): each hook call gets 10,000,000 steps, 10,000,000 cells and depth 372 by default (`bench_rt::Budget::default`), and a per-frame Program meets the frame's wall time first. Write each where a reader looks for it, in the page's own voice; check each claim against the checker or a test before writing it.

      Out of scope: the image node's attributes (PicRC4 documents them), the host pages (the spec leaf), hex (the language leaf).
    criteria:
      - "Each of the eight gaps is answered in the page where a reader looks, each claim checked against the checker or a run, listed in the report with file and rule id"

  - title: "The date package in Bench"
    ref: pkg-date
    desc: |
      Why: the paper dogfood's habit leg wrote 15 lines of civil-date math because `WallTime` gives a day number and no date (findings item 3). Date math is pure and belongs in Bench, not the host (converge stage 2 ships `date` in Bench).

      What: a kit package in bench/packages/ (read bench/README.md for how a kit package is laid out and tested): a local day number (as `localDay` gives, an `i64`) to year, month and day and back, the weekday, month lengths and leap years, days between two dates, adding days and months, and formatting (ISO `YYYY-MM-DD` and a few named forms). It takes day numbers, so it does not depend on the host package or the WallTime leaf, and runs on every engine.
    criteria:
      - "The package round-trips every day from year 1 to 9999 between day number and date, a test on the tree and compiled engines"

  - title: "The csv package in Bench"
    ref: pkg-csv
    desc: |
      Why: the CSV explorer (stage 0's paper task, stage 2's dogfood, stage 4's CLI) parses a person's file; converge stage 2 ships `csv` in Bench.

      What: a kit package in bench/packages/: RFC 4180 parsing (quoted fields, doubled quotes, newlines inside quotes, CRLF and LF, a trailing newline or none) of a `String` into rows of fields, with a header row option, and writing rows back; a malformed input is a failure value, never a trap; a budget-aware form for a large file (parse a window of rows, or rows from a byte offset, so a Program can slice the work across steps).
    criteria:
      - "Tests cover RFC 4180's cases and a malformed input, on the tree and compiled engines, and a 1 MB file parses within a hook's default budget"

  - title: "The json package in Bench"
    ref: pkg-json
    desc: |
      Why: a person's own data often arrives as JSON; converge stage 2 ships `json` in Bench.

      What: a kit package in bench/packages/: a `Json` value (a union of null, bool, number, string, array, object with keys in order), `parse` from a `String` (RFC 8259; a failure value with the position on bad input, never a trap), `print` (compact and indented), and typed reads (a field as a number, a string, a list, each optional). Numbers are `f64`, as the kit's JSON holds them (bench/LANGUAGE.md [num.wide] says a 64-bit integer is a string of digits); say so in the package's docs.
    criteria:
      - "Tests cover RFC 8259's cases, a malformed input with its position, and a print-parse round trip, on the tree and compiled engines"

  - title: "The png package in Bench: decode and encode"
    ref: pkg-png
    desc: |
      Why: converge row 14 picked a PNG decoder written in Bench as a kit package (deterministic everywhere, and a showcase); decision 1 of project/2026-12-09-stage-2-host-contract-plan.md makes it how stage 2's photo filter reads a picked picture, and it serves stage 1's image filter over a bundled image (`file <c>: Bytes`).

      What: a kit package in bench/packages/: decode a PNG's `Bytes` (zlib inflate, the five row filters, 8-bit RGBA, RGB, gray and gray-alpha, palette; 16-bit and interlaced may be refused as a failure value saying so) to width, height and RGBA `Bytes` in the layout the `image` node draws; encode RGBA `Bytes` to a valid PNG (stored or fixed-Huffman deflate is fine; say which). A bad file is a failure value, never a trap. Measure decoding a 1024x1024 PNG on the IR and compiled engines against the hook's default budget, and say in the package's docs how to slice a larger one across steps if it does not fit.
    criteria:
      - "Decoding a set of reference PNGs (each color type, each filter) gives the expected RGBA on the tree and compiled engines, and encode then decode round-trips"
      - "The 1024x1024 decode's steps and wall time on the IR and compiled engines are recorded in the package's README with the command"

  - title: "Stage 2 dogfood: a CSV explorer, the habit tracker reopened, a photo filter and CHIP-8, built for real"
    ref: dogfood
    blockedBy: [file, date, persist, save, verbs, lang, docs, pkg-date, pkg-csv, pkg-json, pkg-png]
    desc: |
      Why: the stage's definition of done (each stage closes on a blind dogfood with a non-game leg; project/dogfooding.md).

      What: blind legs build stage 0's paper tasks for real (scripts/host-dogfood/ holds their tasks and the paper legs' files): a CSV explorer of the person's file (non-game), a habit tracker reopened the next day (non-game: `--store` twice with a later `--now`, and in an artifact), a photo filter over a picked PNG with a saved result (non-game), and CHIP-8 with a picked ROM (game). Each runs headless and in an artifact. Legs: Sonnet plus at least one Haiku (memory dogfood-tiers), and a guide-trial arm (DeepSeek via OpenCode, Qwen via pi). Trial metrics on every leg (tokens in and out, wb calls errored and ok, wall).
    criteria:
      - "A findings doc records each leg's model, friction and metrics"
      - "Each leg's workbench runs headless and in an artifact, with screenshots"
      - "The habit tracker keeps its values across two headless runs and across a reload in an artifact"
      - "The best leg per task joins the gallery and bench/HOST.md drops its last 'not built' marker"
```
