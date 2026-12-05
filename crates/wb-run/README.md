# wb-run: a Bench Program's run

Plays one Bench Program: builds it, reads the clock its language declares, runs `init`, then `step` at each instant with its event and value ports, `Time` and `Rng`, and keeps a log of every outside input and a sha256 of the state after every step, so a replay of the log shows the same run. It is the first pass of [kit/run](../../kit/run/README.md) in Rust (leaf `DlGHRP`, [the migration plan](../../project/2026-12-04-rust-core-migration-plan.md)): one Program, no composition; its timeline (checkpoints, rewind, the later history) is leaf `Gd9hhF`'s, its rebuilds `CDuNRA`'s and its driver `e8cGfo`'s. The run-time rules are [MODULES.md](../../kit/bench/MODULES.md)'s (Ports, Build time and run time, `[decide.default-clock]`, `[decide.rng]`, `[decide.time]`, `[decide.event-overflow]`); kit/run's README is the behavioral reference where it carries over (below). Programs run through [bench-eval](../bench-eval/README.md); states hash through [bench-rt](../bench-rt/README.md)'s canonical binary form. No I/O, no crate beyond the workspace's, builds for `wasm32-unknown-unknown`.

```rust,ignore
use wb_run::{Input, Run, RunOptions, Seconds, replay};

let mut run = Run::start(&checked, "lisp", RunOptions { seed: 1, ..Default::default() })?;
run.input(Input::event(Seconds::new(1, 2).unwrap(), "pick", parse(r#"{"language": "json", "example": 0}"#)?))?;
run.input(Input::param(Seconds::new(1, 1).unwrap(), "minUnits", parse("300")?))?;
run.run_until(Seconds::new(2, 1).unwrap())?;
run.text()?;                                   // the `text` hook on the state now
run.outputs();                                 // the state's `out` fields
let record = run.record();                     // log, init hash, one hash per step, T
assert!(replay(&checked, &record, Default::default())?.diverged.is_none());
```

## API

| Item | Does |
|---|---|
| `Run::start(&Checked, program, RunOptions { seed, budget, checkpoint_every })` | builds (bench-eval's `Program::build`: every `let`, `check`, `describe`), finds the Program's language, reads its clock (`clock(p)`, or `.demand` with none), runs `init(p)` and hashes the state. Refused: N009 (no such Program), N022 (it does not build, has no `init`, or the files hold more than one language), N006 (a clock that is not one), N015 (a trap in `clock` or `init`). `checkpoint_every` (default 1 s; 0 keeps one at every instant) only sets how far a rewind replays |
| `run.input(Input)` | logs an outside input, stamped (`Seconds`), converted from JSON as it is logged. `Input::event(t, name, value)`: one record on an event input; a union port's case by the case's name with the case's fields (`{"n": 2}`, or `null` for a case with none). `Input::value(t, name, value)`: a value input from its stamp on. `Input::param(t, name, value)`: a top-level param from its stamp on. Refused, nothing logged: N021 (a stamp at or before the last instant run), N011 (no input of that kind by that name), N012 (a value that does not read as the type, a name the Program did not declare included), N008 (a param value that is not a number, not whole for `Param<int>`, or outside its `in:` range) |
| `run.step()`, `run.run_until(t)`, `run.next_instant()` | runs the next instant (its stamp, or `None` when none is due), or every instant at or before `t` and stands at `t`; however a run is chunked it runs the same instants. A trap stops the run (N015, with the instant): `stopped()` says so and no instant is due after it. On a demand clock `step` also makes the instant of an input the later history holds |
| `run.rewind(t, Later::Drop \| Later::Keep)`, `run.checkpoints()` | back to `t`: the nearest checkpoint at or before it restored (the state, the queues, the value inputs and what the last step read of them, the params, the `Rng`, the stop taken back), the run forward to `t`, where it stands. The inputs stamped after `t` leave the log: `Drop` drops them and any later history (a branch); `Keep` holds them as the later history. An instant that traps on the way is an `Err`, as in `run_until`. `checkpoints()`: the instant each stands at, `None` for the start's |
| `run.later()`, `run.drop_later()` | the T the later history lasts to while it is ahead of `run.t()`, else `None`; `drop_later` discards it. `run_until` and `step` put each held input back in the log as they pass its stamp, so running forward makes the instants and hashes the run made before; at that T it is used up |
| `run.text()`, `run.outputs()`, `run.output_json(name)`, `run.state()`, `run.state_json()` | the `text` hook on the state now; the value outputs (the state's `out` fields, derived ones included, `[port.out-path]`); the state |
| `run.emitted()` | every record an event output (`inout [<Rec> max <n>]`) pushed, with the instant that pushed it |
| `Run::start_source(&Source, program, options)`, `Store`, `Source`, `replay_source` | a run that can rebuild from text. `Source { store, provider, entry_path, entry_text, packages }` names the entry text and where the other files come from; the `Store` (the host owns it beside the run) keeps every `Checked` the run makes, since a `Program` borrows its `Checked` and a rewind brings an older one back. `replay_source` is `replay` for a log with rebuilds |
| `Input::rebuild(t, text)`, `run.refusal(&input)`, `run.takes(&input)`, `run.rebuild_now(text)` | a rebuild input carries the whole new entry text as its value and is logged like any input. It lands at its stamp, between instants. `refusal`: what `input` would be refused for, no effect (a rebuild that would fail is not refused; it is logged and fails). `takes`: false for a refusal and for a rebuild that would fail (tried now, init and all; the build is kept for the rebuild after it). `rebuild_now`: an edit at once, all or none, stamped at the run's T (a millisecond past the last instant when one ran there), the later history dropped; on failure the run and log are as before |
| `run.revision()`, `run.edited()`, `run.build_key()`, `run.build_events()`, `run.notes()` | the build's revision (from 1; a changed key or a build-time param bumps it); the text the last changing rebuild put in force; the key; one `BuildEvent` per rebuild that landed (failed and same-key ones included; `Cause::Param` for a param's); `Note { code, t, message, param }` for what the run noted and went on from (N001, N008, N017, a failed rebuild's code). A rewind takes back what came after it |
| `Pacing` (`RunOptions { pacing, catch_up }`), `Input::frame(t, capped)`, `run.last_frame()`, `run.framed()`, `run.jumps()` | how time passes: `Nominal` (headless, the default: a `.frame` Program steps at every multiple of 1/60 s), `Display` (it steps at the frames logged as inputs, one at T = 0 first; `run_until` logs the nominal grid's frames to its target), `None` (no clock: a `.demand` Program only, no checkpoint after the start's). `catch_up` is the cap on how far a logged frame may move T past the frame before it (default 1/15 s). A frame input is `null`, or `{"wall": <seconds>}` for one the cap held back; a headless run refuses it (N011). The record carries `pacing` and `catchUp` (`replay` reads them) |
| `Driver::new()`, `driver.frame(&mut run, wall)`, `driver.step(&mut run)`, `pause`, `resume(&run)`, `paused` | the real-time driver as a library: the host passes each display frame's wall seconds and the driver does the arithmetic, so it holds no clock, no run and nothing that does not build for wasm. `frame` logs a frame at T + `wall` (to the millisecond, at most the cap past the last frame, a capped one with its wall time) and runs to it; returns its T, or `None` when paused, merged into the next frame (nearer than 1/240 s), or no clock. `step` runs the next instant, paused or not (a frame Program: at most a nominal frame past the last frame, logging it). A move of the run's place by anything but the driver (`run.jumps()` changed) resets the display to the run's T |
| `run.params()`, `run.param_value(name)` | the top-level params (`ParamInfo { name, decl, int, range }`, range from literal `in:` bounds) and their values now |
| `run.ports()`, `run.clock()`, `run.dropped(port)`, `run.t()` | the `step` ports (`PortKind`: `EventIn { max, cases, case_max }`, `EventLast`, `EventOut`, `Value { default: Option<ValueDefault> }` (the default's expression), `Time`, `Rng`), the clock, what a `last <n>` input dropped, where the run stands |
| `run.log()`, `run.hashes()`, `run.init_hash()`, `run.record()` | the input log (`RunLog { program, seed, inputs }`); one `StepHash { t, hash, inputs }` per instant that stepped, `inputs` the log indexes applied at it; `RunRecord` (log, init hash, hashes, T, where it stopped), with `to_json`/`to_text`/`from_json` (`"format": "wb-run-record"`) |
| `replay(&Checked, &RunRecord, Budget)` | runs the log again and compares the init hash, every step's instant and hash, the count of steps and where it stopped: `Replay { diverged: Option<RunError>, run }`, N005 at the first difference. An input the new run refuses is an `Err`, not a divergence |
| `Seconds` | exact non-negative rational seconds: `new(n, d)`, `from_f64` (kit/run's rule: the fraction with denominator up to 1000 within 1e-12, else the nearest microsecond), `parse`/`text` (`"n/d"`), `plus`, `times`, `as_f64` |
| `CODES` | the registry slice (below) |
| `Build`, `BuildKey`, `RecordingSources`, `next_revision`, `BuildEvent`, `why` | build keys: a key over everything the checker read (recorded at the `SourceProvider` seam) plus the entry, Program, budget, package keys and kit version; revisions, build events and the why text. See [BUILD_KEYS.md](BUILD_KEYS.md) |

## How a run goes

- **Time is exact.** Instants are `Seconds`. A `.tick(<s>)` Program steps at every multiple of its period from 0, a `.frame` one at every multiple of 1/60 s (headless), and a `.demand` one only at an instant an input makes.
- **An instant applies the inputs stamped by it first**, in stamp order then log order: an event record joins its port's queue, a value input's value and a param's value are set. Then the Program steps: the ready records of each event input (up to its max; a `last <n>` input keeps the latest `n` and drops the rest), each value input's value (or its default, evaluated at this step, so a default that reads a param reads it live; a default that traps stops the run as N015 naming the input; none and no default is N023), `Time { now, dt }`, the run's `Rng`, an empty list per event output. The state, the event outputs and the `Rng` come back through the hook's `inout`s.
- **A demand Program steps** when a record is ready for it, a value input changed since its last step, or a param changed. Records left past a max make the next instant a millisecond later, so a burst finishes without waiting for another input.
- **A param** is a top-level `let` of `Param<f64>` or `Param<int>`. An input sets its live value in the interpreter (bench-eval's `set_param`), so every lambda and hook that reads `<param>.value` reads it from the stamp on (`[param.id]`); constants computed from it at build time keep their build value.
- **The hash** after `init` and after each step is bench-rt's `state_hash`: sha256 of the state's canonical binary form, which this leaf extended to names, `<Name>.Value`s and ranged numbers.

## Decisions the references leave open

Each is reported to the integrator; a ruling can overturn one.

- **A demand Program has no instant at 0.** *(Ben ruled, 2026-12-05.)* `[lang.clock]` says `.demand` steps "only when an input arrives or a param changes"; `init` gives the first state. Passed over: kit/run's one instant at 0 for every demand part (leaf `EVZck1`), which served a composed page's first frame; a workbench can add it when composition lands.
- **A step takes ready records in order until the next would pass the total or its own case's limit** (`[port.case-max]`, `ports::deliverable`): that record and every one after it wait, so one case's burst holds back later records of other cases and none is lost.
- **Records past a max make an instant a millisecond later on a demand clock** *(Ben ruled, 2026-12-05.)* (`[decide.event-overflow]`: "the rest wait for the next step"). Passed over: waiting for the next input (kit/run's "Not built" line; a burst of edits would show the eighth until the next key), and stepping again at the same instant (two steps with `dt` 0 at one T).
- **On `.demand`, `t.now` is the instant's stamp** (`[decide.time]`'s "the host's time when the step runs"): the host stamps an input with its time, the log keeps the stamp, and a replay reads the same time. `dt` is the time since the last step, 0 at the first, on every clock.
- **A tick under a microsecond is refused (N006)** with zero, negative and non-finite periods: as `Seconds` it would read as zero.
- **One `Rng` stream per run**, seeded with `RunOptions::seed`, carried from step to step; `init` gets none (its signature has none).
- **Every event output is kept** (`emitted`), not only tapped ones: one Program has no wire to send them on. A checkpoint keeps their count, so a rewind drops what came after its target (kit/run's taps).
- **A name in an input reads from its text** and is checked: a data kind's against the file's names, a Program-declared kind's against the names the running Program declared (bench-eval's `json_to_val`). A wrong name is N012 at logging, so `[name.read]` holds.
- **Checkpoints are taken on every clock** *(leaf `Gd9hhF`)*. kit/run's "No timeline with no clock" turns on the composed clock source (`"none"`), which one Program does not have; a demand Program's instants are its inputs', and checkpointing them costs no more than a ticking one's. `checkpoint_every` of 0 is allowed (a checkpoint at every instant): kit/run refuses it because a JS run would keep one forever per frame; here it is a test's choice and costs memory only.
- **After a kept history plays back, the log holds the same inputs, not always in the same order** *(leaf `Gd9hhF`)*. kit/run's log is in stamp order, so "the log is what it was" holds there; this log is in logging order, and a released input is appended as the run passes its stamp. Inputs of one stamp keep their order (they leave and return together), so every instant applies the same inputs in the same order and the hashes agree; `StepHash::inputs` is renumbered when a rewind takes inputs off the log.
- **A rewind past a stop stops again and returns the trap** *(leaf `Gd9hhF`)*, as `run_until` does; kit/run's rewind has no error to return (a stop is `run.stopped`). The run is rewound either way.
- **The log and the record are JSON** with values in bench-rt's JSON form, stamps as `"n/d"` text and hashes as hex: readable without the program. The record's binary form is not built.

## Rebuilds (leaf `CDuNRA`)

Each is reported to the integrator; a ruling can overturn one.

- **A rebuild is an instant of its own that does not step off the clock's grid.** It lands at its stamp, applying the inputs stamped before it (and logged before it at its stamp) to the old build and the rest to the new one; the Program steps there only if the new clock has an instant at that time (so a 0.25 s tick run rebuilt at 1.1 s to a 0.5 s one steps at 1.5 s). On a demand clock it makes no step (no wake): init gave the state. Passed over: applying at the next instant of the old clock (kit/run's own words: "the first on its clock at or after the stamp" means the new clock's), and a step at every rebuild on a demand clock (kit/run's "steps after a rebuild"; it would re-introduce the step at 0 Ben ruled out).
- **Inputs are converted when they apply, not when they are logged.** The log holds JSON (`Logged` is the `Input`); validation at logging is against the build in force, and an input that no longer reads when it applies (a rebuild between changed the ports) is noted and dropped. This is what keeps a rewind across a rebuild consistent: a pending input is read by whichever build is in force when its stamp passes.
- **The build in force is an `Epoch`; the others a rewind may need are parked.** Each checkpoint names its epoch; a restore brings it back and drops the parked ones no checkpoint stands in. A rewind to before a rebuild's stamp undoes it and the rebuild input is pending again (a keeping rewind holds it in the later history); running forward builds again (one check and build; the candidate `takes` or `rebuild_now` tried last is reused when the text and params match). Passed over: keeping every epoch for reuse by key (more memory for a saved build).
- **`Store` and `Source`, no `unsafe`.** A `Program<'a>` borrows its `Checked`, so a run that rebuilds needs somewhere that outlives it to keep each `Checked`: the host's append-only `Store` (a `OnceCell` chain; never moves or frees a node). It grows by one `Checked` per distinct text tried. Passed over: a self-referential run (needs `unsafe`, denied workspace-wide), or `Rc<Checked>` inside bench-eval's `Program` (a change to a crate this leaf does not own).
- **A param input rebuilds when a constant reads it.** Build-time `let`s computed from a param (`let base: int = boost.value * 3`) keep their build value under `set_param`. kit/run's ruling is that such a param rebuilds the part (N010 with no `build`, N017 when the build refuses), so here: the constants are built again with the params the run has set (bench-eval's new `Program::new_with_params`) and compared by their text with those in force, params aside; no difference sets the param live as before (the common case: a slider read only by a hook); a difference builds the Program again from the same `Checked` with the values, runs `init` again (the state restarts, as kit/run's restarted part) and bumps the revision. Every param input pays one constants build. Passed over: recording which params the build reads (an evaluator change; un-park if a measured slider is slow), and keeping the live-only behavior for every param (a stale `base`).
- **The key does not move for a param rebuild.** The build key is of the text; a param rebuild's event says `changed` with `Cause::Param` and the revision bumps, but the key stays. Passed over: a key that includes the set params (it would make an edit that matches a param rebuild's build look different).
- **N010 is a rebuild input with no source.** kit/run's N010 is a param input in a run with no `build(part, params)`; here a param rebuild needs only the `Checked`, so that case does not exist, and the code means the nearest thing: a run started from a `Checked` has no text to rebuild from. N017 and N008 are kit/run's: N017 judged as the input is logged when no rebuild or param input waits at or before its stamp (the build it would be under is the one in force), else as it applies; N008 as it applies, when the record in force refuses a value already set.
- **A param the run set survives a rebuild** when the new record still has it and it fits; one that does not is noted (N008) and the new default is used. Params no input set take the new record's defaults.
- **Waiting records and value inputs are carried by port name** through JSON; one that no longer reads is dropped with one N001 note per port. `emitted` keeps records as sent (their `Val`s belong to the build that sent them).
- **A rebuild restarts a stopped run** (kit/run: "a rebuild that changes its build restarts it"): it makes an instant even when stopped.
- **The record carries no rebuild marks.** A replay compares state hashes, which a rebuild's init and later steps move; a rebuild whose init alone differs and that no step follows is not detected. Not built: marks in the record's JSON.
- **An unchanged key leaves `edited()` as it was.** The text is the same, so there is nothing to put in force.

## The driver and real time (leaf `e8cGfo`)

- **One `Pacing` for what kit/run splits in two.** kit/run's `frames: "nominal"|"display"` option and the composed record's clock source `"display"|"none"` are two settings; one Program has no composed record, and "none" with a `.frame` Program is refused anyway, so a three-valued `Pacing` carries both. Passed over: two options (an unreachable fourth combination, a display run with no clock).
- **The driver holds no run.** kit/run's `createDriver(run)` closes over the run; here each call takes `&mut Run`, so the run can be rewound, rebuilt or replayed by the host between calls and the driver follows through `run.jumps()`. It is a plain struct with no clock: the host passes the wall seconds, so it is testable with scripted frames and builds for wasm.
- **Frames are inputs, held and rewound like any.** A frame is logged (so a replay steps at the same T), is held in the later history and returns as the run passes it, and a rewind takes the later ones off the log. `last_frame` reads a sorted list of the logged stamps (binary search), not the applied inputs, so a tick Program in a display run, which makes no instant at a frame, still has one.
- **A demand Program makes no instant at a frame.** Frame inputs wait in the log until some instant applies them; they never wake it.
- **The N001 note is one `Note`, rewritten in place** and restored by a checkpoint with the slowdown state, so a rewind keeps it as it stood. Its wording uses `x` for kit/run's multiplication sign.
- **`Pacing::None` takes no checkpoints after the start's** (kit/run's "No timeline with no clock", which this leaf builds; it reverses nothing in `Gd9hhF`'s decision, which said one Program on any clock has a timeline: that holds for `Nominal` and `Display`). A rewind in such a run replays forward from the start.
- **Not built: the driver in a composed run, the `frame` log entries of several parts, a frame input's `kept` field.** kit/run writes the cap beside a capped frame's wall time; the run's own `catch_up` is the one in force and the record carries it.

## kit/run's invariants here

| kit/run invariant | Here |
|---|---|
| One workbench time, exact | kept: `Seconds`; `tests/seconds.rs`, `tests/run.rs` (tick, frame) |
| A run is a pure function of the record, params and log; replay compares state hashes (N005) | kept: `tests/replay.rs`, `tests/modules_run.rs` (seed), the wasm check below |
| Events exactly once, in order; a step takes at most its max | kept, with MODULES.md's rule for what waits: `tests/run.rs`, `tests/modules_run.rs` |
| The inputs of one stamp apply one at a time, in log order; a run is the same however it is chunked | kept for one Program (no input changes whether an instant exists, except on demand, where each makes one): `tests/run.rs` |
| An input stamped behind `run.T` but after the last instant run is accepted; at or before the last instant it is refused | kept: `tests/run.rs` (N021) |
| A demand part's wake test (an Event, a value input that changed, a param that changed) | kept: `tests/modules_run.rs`, the data legs; it survives a rewind (a checkpoint holds what the last step read and whether a param changed since): `tests/timeline.rs` |
| A demand part steps at an instant at 0 | changed: see Decisions |
| Steps are checked: a throw or trap stops the part (N004, N015) | kept: `tests/run.rs` (N015), `tests/replay.rs` (a stop replays) |
| Steps are checked: `checkState` and the extensible-struct check (N002, N003) | dropped: the checker types every hook, and the binary encoder refuses a value that is not of the state's type |
| Steps are checked: a development run steps twice and compares (N003) | dropped: a Bench hook cannot reach a clock, `Math.random` or module state (`[time.pure]`, `[fn.lambda]`); the replay test is the determinism oracle |
| Each record carries `$T` | dropped: a Bench record has the fields its type declares; a Program that needs a time takes `t: Time` |
| The `in` input: checked against the input's seam as it is logged (N012), defaults filled | kept as `Input::event` (bench-rt's JSON reader fills defaults) |
| The clock source is the composed record's (`display`, `none`); the page part; delta Controls; wire order; crossing a wire; param wires; re-planning on a rebuild | not here: they belong to the composition (workbench stage 4) and the seams leaf |
| Checkpoints every `checkpointEvery` of T; a rewind restores the nearest and replays to its target, where the run then stands; it takes a stop back | kept (`Gd9hhF`): `tests/timeline.rs`; on every clock, and an interval of 0 allowed (Decisions) |
| A rewind is a branch: inputs after its target are dropped; a rewind to T then the same inputs reach the same hashes | kept: `tests/timeline.rs`, seeded |
| The later history (`keepLater`): held inputs are not in the log, a record replays at any moment, running forward plays them again, `dropLater` discards, a dropping rewind discards; a keeping rewind with nothing to go back over leaves the log | kept: `tests/timeline.rs`; the log's order after it changed (Decisions) |
| `tapped` kept with the checkpoints | kept as `emitted`, truncated by a rewind |
| `takes` (the rebuild half), `refusal`, `rebuild_now` | built (`CDuNRA`): see the rebuild rows below and "Rebuilds" |
| `jumps`, the driver inside a later history, frames not logged inside it | built (`e8cGfo`): `run.jumps()`, `Driver::step`/`frame` over `run.later()`, `log_frames_to` skips a later history: `tests/driver.rs` |
| `addLater` | not built: it serves a host judging edits |
| Rebuilds land between instants, at their own stamp, on any clock; a part a rebuild restarts has its first instant at the first on its clock at or after the stamp | kept (`CDuNRA`): a rebuild makes an instant at its stamp that steps only if the clock has one there; the new clock's grid starts at the stamp: `tests/rebuild.rs` |
| Text edits on the timeline: `run.edited`, a rewind before a rebuild undoes it, a held rebuild plays again | kept (`CDuNRA`): `Epoch`s parked beside the one in force, each checkpoint names its epoch: `tests/rebuild.rs` |
| A rebuild is all or none; a failed rebuild keeps the previous revision and params and writes a not-ok event; an unchanged key keeps the Program and the revision | kept (`CDuNRA`): `tests/rebuild.rs` |
| A param that build-time code reads rebuilds (N010 with no `build`, N017 when the build refuses, N008 when the record in force refuses it) | changed (`CDuNRA`): a param input whose value changes a constant rebuilds the Program from the same Checked, init runs again; N010 is a rebuild input with no source; see Decisions |
| The Event queues are kept across a rebuild; a restarted part gets its state Controls' last records again; re-planning; the composed record | queues kept, by port name (a record that no longer reads is dropped, N001); the rest belongs to the composition |
| Real time slows instead of dropping: the catch-up cap, a frame merged into the next closer than 1/240 s, a capped frame logged with its wall time, one N001 for all slowdowns | kept (`e8cGfo`): `Driver::frame`, `Run::catch_up`: `tests/driver.rs` |
| Run control: `pause`, `resume`, `step` (a step goes at most one nominal frame past the last frame and logs it), a jump by anything else resets the display | kept (`e8cGfo`): `Driver`, `Run::jumps` |
| A display run starts at a frame at T = 0; `run_until` on one logs the nominal grid's frames up to its target (never one off the grid), so chunking changes nothing | kept (`e8cGfo`): `Pacing::Display` |
| No timeline with no clock (clock source `"none"`): no checkpoint after the start's, a rewind replays from the start, the driver's frame logs nothing and runs what is due at T, a tick or frame part is N016 | kept (`e8cGfo`): `Pacing::None` |

## Seams

`wb_run::seam`: `compare(from, to) -> Vec<Mismatch>` matches two packages' port types by shape (`[port.shape]`, `[settle.port-shape]`): the same fields with the same types, in any order, whatever each package calls its record; `convert(from, to, &val)` gives the value in the other side's declarations, or the same mismatches and nothing converted; `shape_hash(side, &val)` is a name-free, order-free hash, since bench-rt's state hash writes names and declaration order. Codes S201 to S204 keep kit/workbench's meanings; S209 to S212 are new (`seam::SEAM_CODES`). The decisions, each with what kit/seam does instead, are the module docs at the top of `src/seam.rs`. The main one: **exact, both ways**: kit/seam's dropped extra fields, filled defaults and list-into-a-larger-`max` are refused, since converting would lose or invent data. **Waiting:** frames and units (kit/seam's `point2@<frame>`, rates) have no Bench type until Ben's call `jFFtvF`; their cases are `red_probe_kit_seams_frame_cases` (ignored) in `tests/seams.rs`.

## Codes

| Code | When |
|---|---|
| N001 | a note, not a refusal: a rebuild dropped waiting records or an input that no longer read as the rebuilt Program's types; one for all the slowdowns of a display run (a capped frame: T ran slower than wall time; no record was dropped), written at the first capped frame, rewritten at each and closed by the first that is not |
| N004 | a hook stopped with what is not a trap (the interpreter's internal error, a kit bug), or a state that does not encode |
| N005 | a replay diverged: a state hash, an instant, the count of steps, or where the run stopped |
| N006 | the clock is not one: a tick of zero, a negative or non-finite number, or under a microsecond |
| N008 | a param input's value does not fit the param, or a rebuild's record refuses a param value already set (noted, not applied) |
| N009 | no Program of that name |
| N010 | a rebuild input in a run with no source to rebuild from (started from a `Checked`, not `start_source`) |
| N011 | an input naming no input of that kind (an event to a value input, anything to an output, `t` or `rng`, no such param) |
| N012 | an input's value does not read as the input's type |
| N015 | a hook trapped, or a value input's default did; the run stops at that instant |
| N016 | a Program whose clock is a tick or a frame in a run with no clock (`Pacing::None`) |
| N017 | a param input whose value the build refuses (a constant that reads it traps, or the Program no longer builds): refused as it is logged when settled, else noted as it applies |
| N021 | an input stamped at or before the last instant run |
| N022 | a Program the run cannot play: it does not build, has no `init`, or the files hold more than one language |
| N023 | a step whose value input has no default and no value yet |

N keeps kit/run's numbers where the meaning carries over; N021 on are new (kit/run's last is N020).

## Tests

`cargo test -p wb-run` (150 tests and one prerelease, about 6 s in a debug build, most of it `review_probes.rs`'s chunking sweep).

| File | Holds |
|---|---|
| `tests/run.rs` | a ticking Program with every kind of port: clock, init, instants, `Time`, union send order, what waits past a max, `last`, value inputs and defaults, event outputs, `text`, params, the refusals, chunking, a trap, `.frame`, no `init`, a value input with no default |
| `tests/modules_run.rs` | `[decide.default-clock]`, `[decide.rng]`, `[decide.time]`, `[decide.event-overflow]`, `[port.case-max]`, each `ok!` and `bad!`; bench-check's `tests/coverage_modules.rs` reads the marks |
| `tests/replay.rs` | replay of a seeded run, the record's JSON, the log's inputs per instant, divergences (a hash, an input, an instant, the stop), and the seeded scenario against `tests/golden/seeded.txt` |
| `tests/dogfood_legs.rs` | the stage 2 dogfood's four legs (`scripts/bench-pkg-dogfood/legs/`), run for the first time with scripted inputs; assertions from the task texts |
| `tests/seconds.rs` | `Seconds` |
| `tests/rebuild.rs` | rebuilds: new text between instants, an unchanged key, a failing text changing nothing, the log and replay, a rewind across a rebuild (dropping, keeping, after), `rebuild_now` and `takes`, waiting records carried, a clock change, build-time params and N017/N008, and a seeded property (24 seeds: chunked, replayed and rewound runs with rebuilds agree) |
| `tests/driver.rs` | display frames as inputs, the merge of near frames, the catch-up cap and its one N001 note, pause and step, replay of a driven run, `run_until`'s nominal grid, a rewind over frames and the later history, a headless run and `Pacing::None`, and a seeded property (16 seeds of random driver calls: replay and rewinds agree) |
| `tests/timeline.rs` | checkpoints, a rewind (dropping and keeping), the later history played by `run_until` and by `step`, a stop and a param taken back, the demand wake test across a rewind, and the seeded property: random logs, chunked runs and steps, random rewinds; a dropping rewind then the same inputs reach the same hashes, a keeping one run forward does too, and every record taken along the way replays. Its long version is `#[ignore = "prerelease"]` |
| `tests/wasm/replay.test.mjs` | the seeded scenario (`tests/seeded/mod.rs`) in a wasm build gives the golden text, so its hashes and its replay agree natively and in wasm. Build `cargo build -p wb-run --example wasm_replay --target wasm32-unknown-unknown --profile wasm-dev`, then `node --test crates/wb-run/tests/wasm/replay.test.mjs` (it skips when the wasm is not built) |

## Traps

- **A run refuses to start with N004 "has no binary encoding"** → the state holds a type bench-rt's binary form lacks; add it there (schema tag, encode, decode) with a hand-derived golden, as names and ranges were. (confirmed 2026-12-05)
- **The seeded golden changed** → read the diff first: a change of the interpreter's float math or of the binary form moves every hash; rewrite with `WB_WRITE_GOLDEN=1 cargo test -p wb-run --test replay`, then rebuild the wasm example and rerun its node test. (confirmed 2026-12-05)
- **A long editing session uses more memory** → every distinct text tried keeps its `Checked` in the `Store`; start a new `Store` and a new run from the log to reclaim it. (confirmed 2026-12-05)
- **A param slider is slow on a Program with heavy `let`s** → each param input builds the constants once to see whether any reads it; recording reads in bench-eval would avoid that. (confirmed 2026-12-05)
