# wb-workbench: the workbench composition check

From a built `Workbench` value (a workbench file, `bench/WORKBENCH.md`), it reads every part's ports, clock and frames, plans every wire as data and reports what does not fit, each finding at the step that caused it. It runs nothing but a part's `clock` hook and, for a part whose frames declare an extent, its `init` and those frames on the first state; it hands that state on (`Composition::first`, wb-run's `FirstStates`), so the run started on the same text (`WorkbenchRun::start_source_from`, or `start_from` on the same check), or a rebuild judged on it (`prepare_rebuild_from`), does not evaluate `init` again. The result is the **composed record**: one Rust struct (`Composed`) with a JSON form, which the composed run (wb-run's `WorkbenchRun`), `wb show --json` and a page read: no second definition. The struct is defined in wb-run (`wb_run::composed`, re-exported here), below both crates. It is the kit's `check` for the `Workbench` language (`[wb.check]`), and the Rust side of the retired JS workbench module's composition ([the design](../../project/2026-12-05-workbench-files-in-bench-design.md), section 3). No I/O, no crate beyond the workspace's.

```rust,ignore
let checked = bench_check::check("main.bench", &text, &sources);
let mut built = bench_eval::Program::build(&checked, Budget::default())?;
let c = wb_workbench::compose(&checked, &mut built.program, "survey");
for d in &c.diagnostics { /* FileDiagnostic: the file, code, message, tip, range of the step */ }
if let Some(record) = &c.record { println!("{}", record.to_text()); }
```

## API

| Item | Does |
|---|---|
| `workbenches(&Checked, &Program) -> Vec<String>` | the Programs of a built file that are workbenches (a value of the kit's `Workbench` builder), in declaration order; a part is a Program and is not listed (`tests/it/workbenches.rs`). `wb check`, `wb play` and `wb show` use it to name the workbench |
| `compose(&Checked, &mut Program, name) -> Composition` | judges the workbench `name`. **A part's own problems stop the checks**: a part whose clock cannot be read (S128) ends it there, with no record, since the wires are judged once every part builds |
| `Composition { record, diagnostics }` | `record` is `Some` only when no finding is an error (warnings keep it); `diagnostics` are bench-check's `FileDiagnostic`, in the order the checks ran: wires, loops, wire options and queues, required inputs, param wires, clock, page, edges, conversions |
| `Composed`, `PartRec`, `PortRec`, `WireRec`, `SetRec`, `ConvRec`, `QueueRec`, `ParamWireRec`, `ParamRec`, `EdgeRec`, `Cell` | the record (wb-run's `composed` module): parts (package, clock, ports with their Bench types and maxes, the frames and units the part names), the step `order` within an instant, each wire planned (both types printed, renames, sets with their text and JSON value, each conversion along the frame path, the queue bound), param wires, sliders and who reads them, edges, the clock source, the page tree. A set prints as `{"field", "text", "value"}` |
| `Composed::to_json()`, `to_text()` | the JSON form (`"format": "wb-composed"`), and the same indented one value to a line, which the goldens hold. Not built: reading it back (`from_json`) |

## What it checks

Each code has a file that is refused and one that must still compose, in `tests/` (each test file's heading names its rules; `tests/it/coverage.rs` checks every rule this crate owns is named).

| Code | When | Tests |
|---|---|---|
| S102 | `overflow:` on a value wire or into a `last <n>` input; `delay:` or `overflow:` on a param wire | `rules.rs` |
| S112 | an input, an input of a port per declared name, or a slider wired twice | `wires.rs`, `rules.rs` |
| S113 | an input with no default, or an input per declared name, with no wire | `rules.rs` |
| S114, S115 | a part wired to itself; a loop of wires with no delayed wire (names the loop, the same whatever order the wires are written in) | `wires.rs` |
| S116 | an Event wire whose queue can hold more than the consumer takes a step: an error, or a warning with `overflow:`. The bound is the retired JS workbench module's `queues.js`: producer steps between two consumer steps (from both clocks, exact) times the producer's `max`. A wire into a union input's case is held to that case's own limit (`[port.case-max]`), and the wires into the cases of one port together to its total, since the cases share one queue | `rules.rs`, `composed.rs`, `review55e_probes.rs` |
| S117, S118 | a param wire from the part that reads the slider, or a loop of param wires alone; a warning when the producer steps at a rate | `rules.rs` |
| S123, S128 | `.clock(.none)` beside a part that ticks, once for each; a part whose `clock` traps or gives a tick that never steps (S122, the workbench's audio clock, is retired: a part's own audio clock paces the run) | `rules.rs` |
| S201 to S204, S209 | wb-run's exact seam compare, after renames and sets, with both sides printed in Bench's type syntax | `wires.rs` |
| S205 | a rename on no wire, two into one field, into a field the producer already sends, or written input first | `wires.rs` |
| S207, S208 | a set on an input no wire feeds, on an output's field, on a list's items, or on a field the producer sends | `wires.rs` |
| S251 to S255 | tagged both sides with no frame path (with the `.edge` that would join them); tagged one side only; two paths that disagree; a quantity across a per-axis scale; a point into a vector | `frames.rs` |
| S257 | an edge with a scale of 0, the wrong number of numbers, frames of different dims, two frames of one part, an offset on an edge into or out of a unit, or an edge between two units of one module | `frames.rs` |
| S405 | a part with neither a `text` hook nor a view placed in the page tree (a part with views and no `text` shows its views, one cell each); a part, a view (`<part>.view.<view>`) or a generated view placed twice; a stack of fewer than two views, or a stacked view with no frame or one that is not 2-D | `page.rs`, `views.rs` |
| S251 (stack) | two stacked views whose frames no path joins: the `.edge` that would join them; a stack's layers are placed by the path to the bottom view's frame | `views.rs` |
| S121, S129, S130 | two Controls on one key (S129, an error, when the file's answer is wanted and either is automatic; else S121, a warning); a wire that only repeats the automatic one (S130, a warning; not one written with an option) | `keys.rs` |
| S256 | `word:` or `anchor:` on an edge whose frame has no extent (or is not 2-D), a word between frames of different dims, a word with an anchor, an anchor side with no place or more than two | `extents.rs` |
| S111, S119 | a `page.out.<control>` or `page.out["<part>.<control>"]` no part declares (lists the Controls there are); one shared Control declared two ways by the parts it plays | `page_controls.rs` |
| S102 (page) | `.hide` of an input no Control plays, of one twice, of one a page wire feeds; a page wire into a slider, a page wire with `delay:` or `overflow:` (S112 for an input a page wire and another wire both feed) | `page_controls.rs` |

S210 to S212 are wb-run's seam codes and pass through (`seam::compare` gives them; `wb-run/tests/seams.rs` holds their cases). S211 and S212 cannot be written in a workbench file. B002, B003, B004, B020, S102's address cases and S301 are the checker's (bench-check); **B005 and B006 are A064** ("never called", "called 2 times"), the builder's own count rule, tested in bench-check's `modules_workbench.rs`. Retired: B017, S206. Parked: S124 to S127.

## How it decides

Each is reported to the integrator; a ruling can overturn one.

- **Frames and units are nodes of one graph.** A frame is its part's (`<part>.<frame>`), a unit of the kit's `units` is one node whichever part names it. Each unit's own `in <G>(scale: <n>)` is an edge, so two units of a module need no `.edge`. Paths are shortest by edges, an edge run backward where needed (the retired JS seam module's `frames.js`); a second path must agree (S253). A quantity converts by the scale's magnitude (S254 if the axes differ), a point by scale and offset, a vector by scale; `/s` as its kind.
- **An edge to a frame no port uses is accepted** (decided here): a part names any frame its package declares, as WORKBENCH.md says (review of 3f837d40). Passed over: refusing it, which would refuse the survey fixture, whose `d`, `m` and `c` are declared and no field is tagged with.
- **A refused wire plans nothing**: its conversions are skipped, so one mistake is one finding where it can be (a refused `.edge` also silences the S251 of the wire across it).
- **`.rename` and `.set` are exported step functions, so the build records no site for them**; their site is read from the chain's syntax (the nth call of that name), from its dot to its parenthesis.
- **`Pace { display, none }` has no `audio` member** (leaf `bZwztV`): the heard part's own audio clock paces a composed run (`[wb.audio]`), so S122 is retired and `.clock(.audio)` is the checker's A033.
- **A part's `clock` is called with `Program::hook_of`** (a small addition to bench-eval): `Program::hook` finds the first language that has the hook, and a workbench holds several languages. `site_span` and `program_decl` are the other two.
- **The port reading is wb-run's** (`wb_run::language_at`, by the part's `let`; issue `fS5gMK`): `src/parts.rs` adds only the clock call and the params a part holds. `tests/it/ports.rs` shows the record's port listing and a part's own run agree on every fixture.
- **A part's frames in the record** are the checker's own list (`Checked::part_frames`, bench-check; issue `EoygN9`), not a second rule: the frames the part's package declares, then each `use`'s, by name or, for a `use` with no braces, every unit it exports (`TnmUmg`). `tests/it/frames.rs` holds the record's list to it.
- **A frame resolves package-wide, as the list does** (issue `0B2a4n`): `frame_decl` looks in the language's own file, then the other files of its package (`CheckedFile::pkg`), then the `use`s of its file and of the package's other files (the checker lists a frame a sibling file imports too), so a frame the record lists in a two-file package is one `.edge` can name (`tests/it/package_frames.rs`; before, such an edge was skipped with no finding). A part's `package` in the record is the package's name (`CheckedFile::pkg`), not its language's file's path (a manifest package's file is `<module>.bench`).
- **A `.set` constant with no JSON form is S211** (issue `o6iY94`), not a `null` the run would carry; it needs a value nested past JSON's depth, which the type's own depth check refuses first, so no file shows it.
- **The tag walk** (`src/leaves.rs`) goes through a port's type and its syntax together (the checker keeps a tag beside the type's node), through records, unions, lists and aliases found by name in the same file or any other.

## The retired JS workbench module's cases

The JS suite (`the retired JS workbench module's test/`) is the reference for meaning. Where a case's meaning carries over, a test here holds it (the JS names in parentheses). Where it does not, why:

| JS tests | Here |
|---|---|
| `s-codes`: S112, S113, S114, S115, S116, S117, S118, S123, S128, S201 to S208, S251 to S255, S257 | carried: the tests above |
| `wires.test.js`: S115's loop naming itself the same in every order of the calls; parallel wires closing a loop | carried in part (`rings`): the loop is found from the earliest part; its message names the loop once, not each parallel wire |
| `wire-set-param`: a param wire's seam, S117, S118; a wire constant, S207, S208 | carried (`rules.rs`, `wires.rs`); a value that does not fit its field is the checker's (`Field<T>`), not here |
| `clock.test.js`: S123 once for each part, none under `.display` or nothing | carried |
| `queues` (S116's bound, the frame consumer and the catch-up cap) | carried: `queue.rs` is the same arithmetic; the cases are `rules.rs`'s and the survey's |
| `s-codes`: S102 for a name that is no address, a part named `page` or as a view is | not carried: a workbench's name is its `let`, and a part's name is its `let` (dotted views cannot collide) |
| `s-codes`, `b-codes`: B002, B003, B004, B005, B006, B017, B020, S301 | the checker's: bench-check's `modules_workbench.rs` |
| S206 (a dropped field masks a defaulted one) and `wires.test.js`'s dropped-field cases | retired: matching is exact, so a wire drops and fills nothing (`[wb.wire-fit]`) |
| S111, S119, S121, S129, S130; `view-controls`, `page`, `layout`, `tree`, `own-copy` (page Controls, views, stacks) | carried (`page_controls.rs`, `keys.rs`, `views.rs`) |
| S256, `anchor`, `stretch`, the `fit` and `stretch` edges, `edges.js`'s anchors | carried (`extents.rs`); the words read a frame's extent on the part's first state, so a state-dependent extent is fixed at composition |
| S124 to S127, `families` (`to` families, `.wireEach`, `.leave`) | parked (backlog) |
| `auto-wire` (a page Control wired automatically) | stage 3 |
| `replan`, `composed.test.js`'s re-plan after a rebuild | the composed run's (wb-run); this crate plans once |
| `second-diagnostic`, `tool`, `review` (the printed form of a diagnostic, the tool's rows) | `wb check`'s (leaf `cTZfFJ`, built: `wb-commands`) |
| `coin-bursts` composes with a fit edge's offset | not carried: no `fit` word (stage 3); the camera and survey goldens plan an edge's offset and scale |

The two goldens (`tests/golden/camera.json`, `survey.json`) are the composed records of bench-check's camera and survey fixtures, reviewed by hand against the files (criterion Ro1): the camera plans `focus` as a point x0.001 +0 (lens mm ahead to scene meters deep) and the delayed `to` as x1000 back, with `focal` and `sensor` no conversion (the shared `mm`); the survey plans no conversion, since no field its packages carry is tagged, and records its two edges and a queue of 4 into a consumer that takes 4. Rewrite with `WB_WRITE_GOLDEN=1 cargo test -p wb-workbench --test it composed`, and read the diff.

## Tests

Integration tests are one binary, `tests/it/main.rs` (`cargo test -p wb-workbench --test it [<file name>]`; the file name filters by module). **To add a test file:** put it in `tests/it/`, add `mod <name>;` to `tests/it/main.rs`, and reach a helper folder (`tests/common/`, declared there with `#[path = "../common/mod.rs"]`) as `use crate::common;`, never `mod common;`. A file left loose in `tests/` still builds, as its own binary, but costs a link and runs serially: keep one there only if it needs its own process (a `#[global_allocator]` or process-wide state) and say why in its header. A test over about 2 s goes behind `#[ignore = "prerelease"]`.

`cargo test -p wb-workbench` (about 100 tests, under 1 s): `tests/it/wires.rs` (fit, one wire, loops, rename, set), `tests/it/rules.rs` (required inputs, options and queues, clocks, param wires), `tests/it/frames.rs` (units, frame paths, edges), `tests/it/page.rs`, `tests/it/sites.rs` (a finding's range is its step), `tests/it/composed.rs` (the camera and the survey, with goldens), `tests/it/ports.rs` (the record's ports against wb-run's), `tests/it/coverage.rs`, `tests/it/review55e_probes.rs` (review regressions: union-case limits and conversions). `tests/common/mod.rs` holds the test packages (`hub`, `strict`, `knob`, `plates`): small languages whose ports are made for one family of rules, none a founding example's.

## Traps

- **A finding is at the whole workbench `let`, not a step** → the item has no site: a `.rename` or `.set` is found by its nth call in the chain; a builder step's is bench-eval's item site. (confirmed 2026-12-06)
- **A new test file's wire is refused with "does not check"** → the fixture package must check first; `tests/common/mod.rs` asserts the file checks before it composes. (confirmed 2026-12-06)
