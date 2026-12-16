# A `to:` Control is live in an exported app: design

*2026-12-16, leaf `ajmfnU` (parent `p6EXn9`), by o-to. Design only; nothing built. Ruling (Ben, 2026-12-16): a `to:` Control can be adjusted in an exported app, "since the language contract seems to imply that they're parameters". This doc settles how. Evidence: [the macOS legs findings](2026-12-16-macos-legs-findings.md), theme 1 (six of six CHIP-8 and reaction legs needed it, three faked it, one wrote into run memory). Read for it: VIEWS.md `[control.to]`, `[control.auto]`, `[control.shows]`, `[path.literal]`; MODULES.md `[param.*]`, `[builder.*]`; HOST.md `[host.keep]`, `[host.persist]`; [bench-export's README](../crates/bench-export/README.md) ("The run object", "The record", "The composition", "The macOS folder"); `crates/wb-run/src/log.rs`, `run/param.rs`, `run/rebuild.rs` (`install`), `run/epoch.rs` (`keep_state_of`); `crates/wb-core/src/live/controls.rs`, `live/params.rs`; [the params-in-the-record design](2026-12-09-params-in-the-record-design.md); [the stage 6 design](2026-12-15-stage-6-native-macos-design.md), decision 4, which this supersedes.*

## Needs Ben's eyes

1. **On a demand Program, a moved value runs `init` again.** It does not just step. This matches the page, where moving a `to:` Control edits the literal and the rebuild runs `init` again on a demand Program (`keep_state_of` keeps the state only on a clocked one). The loan explorer and epidemic compute everything in `init` and have no `step`, so if a moved value only stepped, it would change nothing on screen. What it costs: on a demand Program, state that is not `keep` or `persist` starts over when a person moves a value, exactly as it does on the page today. **Recommended.** The other reading treats the value as a run input that the next step reads (how a `Param` behaves when it is played live). Pick it if "parameter" should mean "the run carries on, and only `step` sees the new value". Every init-only Program would then need a `step` written to show the change.
2. **The page keeps logging a rebuild for a `to:` move.** It does not switch to the new entry. On the page the move really does edit the source: the editor shows it, it can be undone, and the file is saved with it. The `rebuild` entry carries that text. The new `target` entry is for hosts that have no text (exported apps). `wb bench play` and `wb play` read both kinds, and a property test holds the two to the same states. **Recommended.** Pick "one entry for every host" if you would rather a page record and an app record be written alike, so a page record could drive an app. Then the page needs a second path (a target entry when the value is live, a rebuild when it is not), and a rebuild would have to drop the targets it overrides.
3. **Top-level params become live in the app too**, under the same ruling: a slider that needs no Control is the most parameter-like thing a Program has. The composition already writes param slots live (`<w>_slider_<name>`). **Recommended.** Pick "`to:` only" to keep the ruling to its exact words. Params would then stay constants in an app.

## The goal, and what today does

The goal to judge by: **a person's change to a parameter takes effect in the running app and replays identically on every engine, and a Bench author changes nothing.**

Today:

- **The page** applies a `to:` write as a source edit. `Live::play_routed` probes `write_literal` and queues an `Op::Preview`/`Op::Commit`. The text is rebuilt (`host().rebuild`) and logged as a `rebuild` entry that carries the whole entry text, with `phase: preview` on each move and a commit at the release. What the rebuild does to the state depends on the clock (`Fresh::keep_state_of`): on a tick, frame or audio clock with the same state type, the old state stands and the next step reads the new builder; **on `.demand` `init` runs again**, with `keep` fields carried (`[host.keep]`), `persist` values carried (`install`) and held value inputs re-read. A target whose literal cannot be written (H011, H012) is drawn disabled.
- **A top-level param** is written into the text the same way (`Live::slide`). Only when its literal cannot be written does the page play a `param` entry into the run (`play_param`). That entry applies live (`Run::apply_param`): the value is set, a demand Program is woken to step, and `init` does not run. When a constant reads the param, the Program is built again (`param_tried`, N017).
- **The C export** builds `p` once, at export, as a snapshot in the run's memory. A `Param` field reads as its build-time value, and the README says "there is no `set_param`". The macOS Controls table leaves out every `to:` Control (README, "The macOS folder"). The record leaves out `params` ("an export's params are constants").
- **The C composition** has `<w>_slider_<name>`. It writes a workbench slider into each reader part's param slot (bench-lir `write_params`) and wakes the part. A slider that a constant reads is refused, found by building the constants with the slider at both ends of its range (`compose/parts.rs`, `rebuilds`).

What the legs met: feed, kill, speed and brush (the dish) and CHIP-8's speed are **plain builder fields, not `Param`s**. So the param slot machinery, which the stage 6 design pointed at, covers none of them.

## Architectures weighed

| | A. Edit entry, replayed as a rebuild | **B. Target entry, applied live everywhere** | C. Lower targets to Params | D. Synthesize an Event input | E. Setter outside the record |
|---|---|---|---|---|---|
| What the app logs | `{kind: "edit", name: <address>, value: <literal>}` | `{kind: "target", name: <address>, value: <value>}` | `{kind: "param", …}` | an event on a made-up port | nothing |
| How wb-run replays it | writes the literal into the text and rebuilds | updates the builder value at the path; then the page's clock rule | the param slot | steps a rewritten Program | cannot |
| Meaning on every engine | the page's, by construction | the page's, held by a property test | the Param's: steps, never `init` | the Program's, rewritten | none |
| Value kinds | all | all (number, int, bool, enum, text, name, vectors, points, optional) | `f64` and `int` only | records only | all |
| Loan explorer (demand, init-only) | works | works | **does nothing**: no step | **does nothing** | breaks replay |
| Cost of a replayed entry | a whole build (a drag of 200 moves is 200 builds) | a path update, plus `init` on demand | a slot write | a step | n/a |
| New machinery | `write_literal` moved below wb-core into wb-run, with package files and versions | a path update on `Val`, a builder setter in each engine, one C writer per target | the language: builder fields as host ids | a Program rewrite in the export | none |
| Author changes | none | none | none | none | none |

**A** is attractive because its meaning cannot drift: a replay really is the page's rebuild. But it pushes the text-edit machinery (`live_host.rs` `write_literal`, a literal held in a package file, versions) down into wb-run. Every replayed move costs a whole build. And a target the page cannot write back (a computed literal, H011) cannot be replayed at all, even though an app can set it perfectly well. **C** fits numbers only and gives a demand Program the wrong meaning (question 1). **D** cannot work, because the hooks read `p.feed`, not the state. **E** was rejected in the findings, since replay breaks.

**Recommend B.** One entry, applied the same way by every engine, at the cost of a path update. Its meaning is defined as "what the page's edit of that one literal does", and a property test against the page's own `rebuild` entry holds it there (see "Tests that hold the meaning").

## The recommendation in detail

### 1. What a change means to a running Program

A `target` entry stamped T sets the builder's value at the entry's path, starting at T: it applies before the step at T, as a `rebuild` or `param` entry does. Then, by clock:

- **Tick, frame or audio clock:** the state stands, and the step at T and every step after it read the new builder. A field that only `init` reads (the dish's `seed`) changes nothing until the Program starts over by its own means (the dish's `sowing` idiom). The page behaves the same.
- **Demand clock:** `init` runs again on the new builder, with the `keep` and `persist` fields of the old state carried, as `install` carries them. The new state has read no held value input, so the run is due and steps when the Program has a `step`. The hash of the new `init` state is a mark in `rebuildInits`, with one `rebuildParams` entry beside it so the two lists keep their invariant. An init-only Program (the loan explorer, epidemic) has no step to hash, so the change shows in the record through that mark. Several target entries at one instant apply in log order, and `init` runs once after the last of them (it is a pure function of the builder and the carried fields, so this equals running it once per entry).
- **A trap in that `init` stops the run at T,** as a trap in a step does: a target entry is a run input, not an edit. A C run cannot recover from a trapped hook (README: "The run is discarded"), so wb-run follows C here, not the page. The page refuses an edit whose rebuild fails, but the page logs no target entries, so the two never meet.
- **The value stays in force through a later rebuild** (a hand-made log that mixes the two kinds), as a set param does ("a param the run set survives a rebuild"). It is dropped, with a note, when the rebuilt Program no longer has the path or the value no longer fits. Pick "a rebuild drops every target" instead if the page ever logs target entries for values it also writes into the text, because there the text is the whole truth.
- **Rewind** restores the targets in force from the checkpoint, beside `set_params`.

### 2. Which targets cannot be live, and how that is found and reported

A target is live when changing it changes nothing in the build except the builder value the hooks are called with. It is not live when:

- **The clock reads it** (the FM synth's `p.settings.sampleRate`, the sequencer synth's `p.rate`). The page's rebuild would move the clock's grid. An app's pacing and its period are fixed at export.
- **A constant the build computes reads the Program's `let`**. The constant would be stale. This is found exactly, and conservatively, from the constants' dependency order (`ck.const_order` and its edges): any constant other than the Program's own `let` that depends on it makes all of that Program's targets not live. No example does this today.
- **It is a `Param` made inside the builder's call** (`.sensor(param(…))`, with no `let`): there is no name to log it under. A `Param` with a `let` is live, as a `param` entry (section 3).

**One function decides, in wb-run** (for example `Run::target_liveness(address) -> Live | NotLive(reason)`). The export calls it. The run calls it again for each entry: it calls the clock hook on the new builder, compares the result, and refuses an entry that moves the clock with a new code (N0xx: "a target entry is not applied: the clock reads it"), dropped with a note as N017 is for a param. At export, the clock is sampled at the target's extremes: a range's ends and the built value, every enum member, both bools, `none` and the built value for an optional, the empty list and the built value for points. A sample can miss a clock that reads a target non-monotonically. The check per entry then makes the miss loud on replay (N005 or N0xx), never silent. The static read sets of hooks were passed over: field-precise reads of a hook do not exist today, and this is the only use for them.

**Reported** at export and in the folder, never as a refusal: `wb export c` prints one line for each target that is not live (`` `rate` is not live in the app: the clock reads it ``), the README lists it under "Not adjustable", and the header has no function for it. Nothing changes in the checker: the author needs to do nothing, and the page draws the Control as it does today.

**What the page cannot write but an app can.** A target whose literal is computed (`.feed(BASE * 2)`, H011), or held in a package file on a single Program's page (H012), is drawn disabled on the page because the page writes source. An app writes the builder value, which is well defined for it, so it is live there. The property test skips those targets, because the page cannot produce the oracle.

Measured over the examples: `grep -rn "control [a-zA-Z]* = \.[a-z]*(to:" examples --include=*.bench` finds 55 `to:` Controls in 9 packages (43 `.number`, 8 `.choice`, 4 `.toggle`, all kinds the macOS panel already draws). Reading each package's `fn clock` by hand, none of them reads a `to:` target, so all 55 would be live. The clocks that read `p` are the FM synth's and the sequencer synth's audio rates, and no `to:` Control in `examples/` points at either.

### 3. Key-path targets

The entry's `name` is the target's address as `ControlTarget.address` spells it (`bench-eval/src/ui.rs`, `target_address`), with the Program's name taken off. In a workbench record it is prefixed with the part's name, as `<part>.host.store` is. Its `value` is bench-rt's JSON form of the target's own type (`val_to_json`), not the Control's `Value<T>` record.

| Target | `name` | `value` | Applied as |
|---|---|---|---|
| `p.<field>` | `feed` | `0.0301` | the field |
| `p.<record>.<field>` | `look.zoom` | `2` | the nested field |
| `p.<list>[<i>].<field>` | `seed[2].r` | `9` | the item's field; the list's count does not change |
| `p.<map>[<name>].<field>` | the address as spelled (`voices[lead].gain`) | `0.5` | the entry's field; the name must be declared |
| optional (`[control.auto]`) | `payment` | `null` (auto) or `1800` | `none` or the value |
| `.points` (`[vec2 max <n>]`) | `curve.pts` | `[[0,0],[1,0.5]]` (bench-rt's form for vectors) | the whole list, at most `<n>` |
| `p.<param>.value`, the param a `let` | n/a | n/a | **the existing `param` entry** under the `let`'s name: live unless a constant reads it, steps, never runs `init` (`[param.id]`) |
| a top-level param (question 3) | n/a | n/a | the existing `param` entry |

The value is checked as an event record's field is: its range, whole for an `int`, finite, a member, a declared name, UTF-8, `max`. A value that fails is refused before it is logged: `WB_REFUSED` in C, nothing changed. A hand-written log with such a value is dropped with a note (N008's wording, `the target `feed` cannot take …`).

### 4. Compositions

- **wb-run:** `WorkbenchRun` routes `<part>.<address>` to the part's run, as it routes `<part>.host.store`. The part's clock decides what the change means (section 1).
- **C:** `<w>_adjust_<part>_<control>(run, …)` for each live `to:` Control of a part, and **`<w>_slider_<name>` is renamed `<w>_adjust_<name>`**: one verb for one act (a person changes a parameter), with its refusals and its wake unchanged. The composition is `.demand` only, so an adjust runs the part's `init` again. A slider stays a param, so it does not.
- **The record:** a composition takes no native record yet (README, "Refused"). When that leaf lands, it logs these entries under the part's prefix. Nothing here waits on it.

### 5. The record entry and its version

```
{"T": "31/60", "kind": "target", "name": "feed", "value": 0.0301}
```

- **A new `InputKind::Target`** (`"target"`), with a `Value` payload, written by `Input::to_json` like any other entry. 59 bytes for the line above (`printf '%s' '<entry>,' | wc -c`), against the page's `rebuild` entry, which carries the whole entry text on every move (the dish's `reaction.bench` is 445 bytes before JSON escaping, `wc -c`).
- **No version key.** The record has none (`format: "wb-run-record"`): it has grown by optional keys and new kinds. An older `wb` refuses the entry by name (`$.log.inputs[3].kind: expected event, value, param, rebuild or frame`), so an older replayer never misreads a new record. Every record written before this reads and writes back as before. That error message gains `target` in the same change.
- **Not a `value` entry under a reserved name.** The findings suggested recording it "the way `host.store` is". `host.store` is a `value` entry under a name the kit reserves for one input at T = 0. A target is not a port, and folding addresses into the `value` namespace would let a port named `feed` collide with a target `feed`.
- **`params` returns to the C record** (the start values, which the export bakes in). "An export's params are constants" stops being true once params can move.
- **The relay log** (`session_run/log.rs`) needs no change: the page writes no target entries, and the generic `Value` payload round-trips anyway.

### 6. The public C API, and what `main.c` may call

The generated header gains one function for each live `to:` Control, named for the Control (its name is its own, `[control.to]`), plus one for each top-level param that no such Control targets:

```
wb_status <p>_adjust_<control>(<p>_run *run, <T> value);              /* f64 or int64_t, bool, the enum, const char *, a vector */
wb_status <p>_adjust_<control>(<p>_run *run, bool has, <T> value);    /* an optional target: has = false is auto (none) */
wb_status <p>_adjust_<control>(<p>_run *run, const <p>_vec2 *pts, uint32_t count);  /* .points */
```

- **The verb is `adjust`**, Ben's word. `set` is taken by value inputs (`<p>_set_<port>`), and `param` is a Bench type with its own meaning. The naming rule claims the prefix, and a clash gets `_2`.
- **It behaves like a give:** checked, then queued (it changes nothing at once), and stamped by the step that takes it. It makes a demand Program due. It is logged once per instant: the last value given before that step. Its header comment names the target's path, its range, its unit, and what the clock does with it ("from the next instant; this Program runs on demand, so `init` runs again").
- **What it does at the step** (`c/session.c`): it calls a **writer the export lowers**, one for each target. The export makes a Bench function `{ var q = p; q.<path> = v; return q }` and lowers it through bench-c with the unit, so copy-on-write and reference counts are the lowering's, not hand-written C. The run then swaps `p`'s home and releases the old `p`. On demand it runs `init` again and copies the `keep` and `persist` fields of the old state into the new one, with a carry function lowered the same way. A `Param` target writes the param's slot, as the composition's slider does.
- **Reading:** `<p>_builder(run)` already returns the builder. It shows the value in force (the old one until the step that takes the adjust).
- **`main.c` may call** `<p>_adjust_*` from any seam, on the run thread, as it calls gives. `wb_macos.h` then says what the findings' theme 7 deferred: a seam does not call `<p>_step`. Nothing new goes into `wb_macos.h`: `main.c` uses the Program's header.
- **Memory:** `<P>_MEMORY_MIN` becomes the largest of `open` plus the first step, measured at the built values and at each live target's extremes, one target at a time. The header's comment names the target that set it (the loan explorer's `years` sets the schedule's length, epidemic's `days` its lists). A run that outgrows its buffer traps `memory`, the loud path that already exists.
- **Every platform gets it,** since it lives in the header: macOS (below), the CLI platform, and ESP32, where `main.c`'s line seam may call it. No platform code changes outside macOS.

### 7. The panel

`controls_<name>.c` gains a row for each live `to:` Control and each live top-level param. Its `give` thunk calls `<p>_adjust_<control>`. Its `read` thunk reads `<p>_builder(run).<path>` (`shows = true`), so the widget shows the value in force after every step, whoever moved it (`main.c`, a key, the panel). The widgets are the ones the panel already draws, in declaration order with the other Controls, as the page's generated form orders them:

- `.number` over a ranged target: a slider, with the target's range, step, log curve and unit. **Over an unranged target** (the loan's `payment: f64?`): a number field with a stepper of its `step`, because a slider needs a range (on the page, a param whose bounds are not number literals already gets only its number field, `[param.slider]`).
- `.toggle`: a checkbox. `.choice`: a pop-up, with `label:` titles. `.text`: a text field.
- **An optional target gets an "auto" checkbox after its field**, as `[control.auto]` draws it on the page: checked while the target is `none`. Checking it sends `none`. Unchecking it sends what the field shows (the `shows:` value when there is one, else the field's last value or the range's first). Moving the field turns auto off. `wbc_value` gains a `none` flag, and `wbc_control` gains `optional`.
- `.vector`, `.color`, `.pick` and `.points` have no widget yet, as now. Their adjust functions exist, and the README lists them under "Adjustable, not drawn". Targets that are not live are listed under "Not adjustable", with the reason.

### 8. The headless `--do` form

**Unchanged:** `--do <steps run>:<control>=<value>`. A `to:` Control's name is its own, so `--do 30:feed=0.03`, `--do 2:biweekly=true`, `--do 2:align=ragged`, `--do 3:payment=none` (Bench's word for auto; the panel's checkbox says "auto"). Text takes the rest of the line. `--shown` prints `to:` Controls and params with the others. Points and vectors are not spelled in `--do` in this slice: `main.c` can call their functions, and the README says so.

### 9. The page and `wb play`

- **The page and `wb run`** (the page's core) keep their `rebuild` entries for `to:` moves (question 2). Nothing on the page changes.
- **`wb bench play` and `wb play`** read `target` entries on every engine (`tree`, `ir`, `lir`, `wasm`, `c`), including in hand-written logs. That gives the kit a headless way to drive a parameter change with no export.
- **Replaying an app's record** works as today: `wb bench play <file>.bench --replay <record>`.

## Tests that hold the meaning

- **The oracle property** (wb-run, a seeded sweep, `wb-sweep`): for each target the page can write back, a log with `target(t, a, v)` and the same log with `rebuild(t, text with a's literal set to v)` give **the same state hash after every instant** and the same `text`. It runs on the dish (frame clock, state kept), the loan explorer (demand, init-only, an optional, a toggle, an int) and one nested-record target (grotesk's `look.zoom`), on `tree`, `lir`, `wasm` and `c`. A demand Program's init marks must agree too.
- **Parity through the folder** (`bench-export` `parity.rs`): `calls_of` draws adjust calls, as it draws gives, sets and sliders. So every exported target in the corpus is played against wb-run's run of the same `target` entries, at every step's hash and text.
- **The record:** an app run with adjusts replays with `wb bench play --replay` on tree, wasm and c. A changed value in a target entry diverges at its instant (N005).

## Second reader: the loan explorer

`examples/loan-explorer`, a non-founding, non-game workbench, read against every section above:

- **Shape.** Two Programs (`first`, `payoff`) of one builder, `Loan`. The clock is `.demand` and there is **no `step`**: `init` is `simulate(p)`. It has six `to:` Controls: `principal` (`f64` 1000 to 1500000, step 5000, `$`), `rate` (`%`, step 0.05), `years` (`int` 1 to 40), `extra`, `biweekly` (`.toggle`), and `payment: f64?` (unranged, optional, no `shows:`).
- **Meaning (section 1).** Moving `rate` in the app queues an adjust. The next wake runs `init` again on the new builder, and the record holds a `target` entry and one init mark. Under the other reading (question 1), the explorer would never change. That is why question 1 is a fork, not a detail.
- **Liveness (section 2).** The clock is a constant `.demand`, and no constant reads `first`, so all six are live.
- **Key paths (section 3).** All plain fields. `payment` exercises `null` and back.
- **API (section 6).** `first_adjust_principal(run, double)`, `first_adjust_years(run, int64_t)`, `first_adjust_biweekly(run, bool)`, `first_adjust_payment(run, bool has, double)`. `first_builder(run)` reads them. `years` drives `MEMORY_MIN` (`simulate` pushes a `balance` entry per month of the term: up to 481 at 40 years, against 361 at the built 30).
- **Panel (section 7).** Five sliders or fields and a checkbox. `payment` is a number field with a stepper of 50 and an auto checkbox, because it has no range.
- **Headless (section 8).** `./first --headless --frames 4 --do 1:years=15 --do 2:payment=1800 --do 3:payment=none --record r.json --shown`, then `wb bench play loan-explorer.bench --program first --replay r.json` on tree, wasm and c.
- **What it found in the design.** The unranged slider, the init-only hash (hence the init marks), and the demand meaning. The dish alone would have found none of them.

The dish (frame clock, state kept, the `sowing` idiom) and CHIP-8 (a tick clock, `speed` as an `int` with step 10 and unit `/s`) are the founding legs' readers, and both are served: C-S's duty cycle and R-S's memory write each become one adjust call.

## Retired or superseded

- **Stage 6 design, decision 4** ("`to:` Controls are left out of the app"), and the `controls` leaf's "Decided" line: correct them in place, as a marked block quote pointing here.
- **bench-export README:** "there is no `set_param`", "`params` is left out" (the C record), and "A `to:` Control … not in the table".
- **The macOS README and header's "fixed for good at export"** wording (the findings' option A) applies only to targets that are not live.
- **`<w>_slider_<name>`** becomes `<w>_adjust_<name>`.
- **Kept, not retired:** the `param` entry (it is how a `Param` moves), and the page's `rebuild` entry for `to:` moves (it is a source edit there).

## Decisions taken, and when to pick another

- **A new entry kind, not a reserved `value` name:** pick the `value` form only if old replayers must accept new records silently, which is the failure a refusal by name prevents.
- **Named by address, not by Control:** the record survives a renamed Control, and a Grip or `bind` could log the same entry. Pick Control names if a record must name what a person touched.
- **The writer lowered at export, not a hand-written C path writer:** the lowering already owns copy-on-write. Pick the hand-written writer (offsets from the descriptor table, copy-on-write by hand) if synthesizing a function into the export's build proves awkward: for example, if `q.<map>[<name>].<field> = v` is refused by the checker, which is the first thing the build leaf probes.
- **wb-run updates `p` as a `Val` and moves it into the engine** (a `set_builder` beside `set_state`), not by running the lowered writer. That is cheaper inside wb-run, and the folder's parity test holds the two together. Pick the lowered writer everywhere if the two ever disagree on a case the parity test cannot reach.
- **Coalesced to one entry per Control per instant,** commits only (no `phase`): the app has no gesture count to keep. Pick previews and commits if an app record is ever shown in the page's timeline.
- **The verb `adjust`.** Pick `tune` or `param` if Ben prefers one: it is a rename.

## Not in this design

- **Actions whose `Gives` are `.edits`** (the dish's Coral, Mitosis, Maze, Holes and Waves presets) as app buttons. Each `edit(p.<field>, v)` is a target entry, so this entry makes them possible. But the export would have to lower the action and interpret its `Gives` in C. Proposed for the backlog, un-parked by a leg that needs presets (R-S built six by hand).
- **The page's record loader** (still parked, 2026-12-12), and the page drawing an app's record.
- **MIDI and gamepad bindings** of a `to:` Control (stage 7).

## Dogfood before the design freezes

A paper round. Nothing is built, so the legs write against draft text. Blind legs: Sonnet, Haiku, and a Qwen through `pi-run.sh` (per the ledger rule), never Opus. Each leg gets what earlier trial arms got: a START.md, an API.md that is the draft header excerpt plus the README's new "Parameters" section (sections 6 to 8 above, written as the header would say them, with placeholders, not this doc), the task, the rules, and a `check.sh` that greps.

- **CHIP-8 (game):** make `-` and `=` lower and raise speed by 10 in `main.c`.
- **Dish (non-game):** make keys 1 to 5 set feed and kill to five presets.
- **Loan explorer (non-game, demand):** write the `--do` sequence that sets a 15-year term, then a fixed 1800 payment, then auto again. Predict the record's entries and what `--shown` prints after each step.

`check.sh` checks that `main.c` calls `<p>_adjust_*`, never `<p>_step`, and never casts `run`, and that the `--do` lines parse. Each leg reports its difficulty (1 to 5), what it had to guess, and the trial metrics (tokens in and out, wb calls ok and errored, wall). Questions to read the reports against: did a leg find `adjust` without being told; did it expect the value to show at once rather than at the next step; did the loan leg predict that `init` runs again; did anyone spell auto as `auto`; did anyone reach for `<p>_builder` to read back. Whatever changes the design, change it, then freeze. Gang it with any other pending macOS doc changes (the findings' themes 2 to 4) into one run.

## Build plan

Not imported. Import under `p6EXn9` once Ben has read "Needs Ben's eyes" (`job import --parent p6EXn9 project/2026-12-16-live-to-controls-design.md`).

```yaml
tasks:
  - title: "Paper dogfood of live to: Controls: three blind legs on the draft API"
    ref: paper
    desc: |
      Why: the target entry and `<p>_adjust_*` are an API agents will write against, and the repo rule is to dogfood a design before freezing it (AGENTS.md, Local rulings). Design: project/2026-12-16-live-to-controls-design.md, "Dogfood before the design freezes".

      What: three blind paper legs (Sonnet, Haiku, and a Qwen through /Users/ben/git/localmodels/scripts/pi-run.sh), each given START.md, an API.md drafted from the design's sections 6 to 8 as the header and README would word them (placeholders, not examples), a task, the rules and a grep check.sh. Tasks: CHIP-8 speed keys in main.c; dish presets on keys 1 to 5; loan explorer's --do sequence, with predicted record entries and --shown lines. A findings doc names each place a leg guessed or was misled, and the design doc is changed in place for whatever the legs show.

      Already decided: blind legs are Sonnet plus at least one Haiku, never Opus; Qwen runs go through the ledger. Gang with the macOS findings' pending doc themes if they are ready.

      Out of scope: building anything.
    criteria:
      - "A dated findings doc in project/ with each leg's difficulty, guesses and trial metrics (tokens in and out, wb calls ok and errored, wall)"
      - "The design doc corrected in place for every finding that changes the API, or a line saying none did"
      - "pi-ledger.py pending prints nothing for the Qwen leg"

  - title: "wb-run: the target entry, applied live on every engine"
    ref: entry
    blockedBy: [paper]
    desc: |
      Why: an exported app has no source text, so a person's move of a `to:` Control must be a run input the record can replay on tree, ir, lir, wasm and c (Ben, 2026-12-16: to: Controls are adjustable in an app). Design, with the options passed over: project/2026-12-16-live-to-controls-design.md, sections 1 to 3, 5 and 9, and "Tests that hold the meaning".

      What: `InputKind::Target` ("target"), `name` the target's address without the Program's name (`feed`, `seed[2].r`, a part's prefixed `<part>.`), `value` bench-rt's JSON of the target's type. Applied at its stamp before that instant's step: the builder is updated at the path as a Val and moved into the engine (a `set_builder` beside `set_state`). On a clocked Program the state stands. On demand, init runs again with keep and persist fields carried as `install` carries them, one init mark per landed change in rebuildInits (and rebuildParams beside it), and the run is due. A trap in that init stops the run. Targets in force live in checkpoints and survive a rebuild while they still read. `Run::target_liveness` decides: not live when the clock's result moves (checked per entry, a new N-code, dropped with a note) or when a constant depends on the Program's let (from the constants' dependency order). WorkbenchRun routes `<part>.<address>`. VIEWS.md `[control.to]` gains the sentence on what a target entry means; crates/wb-run/README.md's record format and Codes.

      Already decided: the meaning is the page's edit of that one literal (clocked: state kept; demand: init again), held by a property test; the page keeps logging rebuild entries; Param targets use the existing `param` entry; no version key, an older wb refuses the kind by name.

      Seams: crates/wb-run/src/log.rs, run/input.rs, run/param.rs (pattern), run/rebuild.rs (`install`'s carrying), run/epoch.rs, run/timeline.rs (checkpoints), engine.rs (each engine's `set_builder`), workbench.rs, codes.rs.

      Open (the builder's call): where the Val path update lives (bench-eval is the likely home); the N-code's number.

      Risks: the demand init mark must keep `rebuild_inits` and `rebuild_params` the same length; a hash a replay compares in a new place may move an existing test's first message (explain if so).

      Second reader (non-game): the loan explorer (demand, init-only, an optional, a toggle, an int).
    criteria:
      - "For each target the page can write back, a log with a target entry and the same log with the rebuild of that literal give the same state hash after every instant and the same text, on tree, lir, wasm and c: the dish, the loan explorer and grotesk's look.zoom (a seeded sweep test, its extremes plus a sample)"
      - "A target the clock reads is refused per entry with the new code and a note; a Program whose constant reads its let reports every target not live (tests)"
      - "A record written before this change reads and writes back byte for byte, and an older-format reader's error names `target` (tests)"
      - "A trap in a demand re-init stops the run at the entry's instant and the record replays to it (a test)"
      - "Rewind across a target entry restores the value in force (a test)"

  - title: "bench-export: <p>_adjust_<control>, the lowered writer, and the C record's target entries"
    ref: cadjust
    blockedBy: [entry]
    desc: |
      Why: the C run must apply the same entry wb-run applies, and main.c and the platforms need one function per parameter. Design: project/2026-12-16-live-to-controls-design.md, sections 2, 5 and 6.

      What: the header declares `<p>_adjust_<control>` for each live `to:` Control and each top-level param no such Control targets (an optional target takes `has`; points take a pointer and a count), checked like a give, queued, stamped by the step that takes it, logged once per instant as a target (or param) entry, making a demand Program due. At the step, the export's lowered writer (`{ var q = p; q.<path> = v; return q }`, made at export and lowered with the unit) replaces p; on demand, init runs again and a lowered carry function copies keep and persist fields; a param target writes its slot as the composition's slider does. MEMORY_MIN is measured at each live target's extremes too, and the header names the target that set it. The C record writes `params`. `wb export c` prints one line per target that is not live, with the reason from `Run::target_liveness`. The composition gets `<w>_adjust_<part>_<control>`, and `<w>_slider_<name>` is renamed `<w>_adjust_<name>`.

      Already decided: the verb `adjust`; one function per Control (by its own name); no refusal at export, only omission with a reason; values outside the target's type answer WB_REFUSED and are never logged.

      Seams: src/header/ (api, names: claim `adjust`), src/session.rs and c/session.c, c/record.c, src/compose/ and c/compose_part.c, src/export.rs (the printed lines), tests/it/parity.rs (`calls_of` draws adjust calls), tests/it/record.rs, tests/it/memory.rs, header goldens (WB_BLESS=1, read the diff), README "The run object", "The record", "The composition".

      Open (the builder's call): probe first whether the checker takes `q.<map>[<name>].<field> = v`; if not, fall back to a hand-written path writer for map targets and say so in the README.

      Risks: copy-on-write of p's blocks shared with the constants image; the snapshot's p must be released like any other block.

      Second reader (non-game): the loan explorer's `first`, beside the dish and CHIP-8.
    criteria:
      - "Every exported target of the parity corpus agrees with wb-run's run of the same entries at every step's hash and text, including adjust calls (parity.rs, default suite sample, prerelease in full)"
      - "An app run of the loan explorer, dish and CHIP-8 with adjusts writes a record that wb bench play --replay accepts on tree, wasm and c (prerelease test)"
      - "A value outside the target's range answers WB_REFUSED and logs nothing (a test)"
      - "MEMORY_MIN covers the loan explorer at years = 40 (memory.rs bisection)"
      - "The composition's renamed slider passes compose.rs unchanged in behavior"

  - title: "macOS: live to: Controls in the panel, --do and --shown"
    ref: panel
    blockedBy: [cadjust]
    desc: |
      Why: the person's knob. Six of six CHIP-8 and reaction legs needed it (project/2026-12-16-macos-legs-findings.md, theme 1). Design: project/2026-12-16-live-to-controls-design.md, sections 7 and 8.

      What: `controls_<name>.c` rows for live `to:` Controls and params, give thunk the adjust, read thunk `<p>_builder(run).<path>`; a slider for a ranged number, a number field with a stepper for an unranged one, a checkbox, a pop-up, a text field; an auto checkbox after an optional target's field (page rules, VIEWS.md `[control.auto]`); `--do <n>:<control>=<value>` with `none` for auto; `--shown` prints them. README sections "Adjustable, not drawn" and "Not adjustable" with reasons; the "fixed for good" wording stays only for targets that are not live. wb_macos.h says a seam does not call `<p>_step`.

      Seams: src/macos/controls.rs, c/macos/platform_macos_controls.{h,c} (`wbc_value` gains `none`, `wbc_control` gains `optional`), platform_macos_panel.m, platform_macos_run.c, the folder README, crates/wb-cli/tests/it/export_macos.rs and its rig (tests/fixtures/macos/rig.bench gains a to: Control of each drawn kind and an optional).

      Second reader (non-game): the loan explorer's six Controls, including the unranged optional `payment`.
    criteria:
      - "The rig's to: Controls play by --do and show by --shown, and the record replays on tree, wasm and c (export_macos.rs, quick)"
      - "A window screenshot of the dish and the loan explorer shows the to: Controls in the panel (the leaf's report)"
      - "Moving a to: Control from main.c moves its widget after the next step (a test reading --shown)"

  - title: "Dual review of the target entry and the C adjust path"
    ref: review
    blockedBy: [cadjust]
    desc: |
      Why: a record format change and a public C API are consequential (AGENTS.md: dual review, Sonnet and Qwen at high thinking, one brief with a "what must never happen" list and a failing probe first). Design: project/2026-12-16-live-to-controls-design.md.

      What must never happen: an app record that replays "ok" though the app applied a value differently; an old record that replays differently; a target entry applied to a stale builder after a rebuild that dropped its path; a refused value logged; a shared block written in place by the C writer.

      What: two independent reviews of `entry` and `cadjust` on one brief; one fixer takes the union, each item tagged by finder; the ledger notes record each reviewer's unique finds and misses.
    criteria:
      - "Both reviews and the fixer's report are in a dated doc; every HIGH finding is fixed or answered"
      - "pi-ledger.py pending prints nothing"

  - title: "Rerun the CHIP-8 and reaction macOS legs, with a loan explorer leg"
    ref: rerun
    blockedBy: [panel, review]
    desc: |
      Why: the findings doc said themes 1 and 2 are large enough to rerun those legs; this closes the live-to: slice with evidence. Design: project/2026-12-16-live-to-controls-design.md; harness: scripts/guide-trial (LEG-NOTE-macos.md, check-macos.js).

      What: the CHIP-8 and reaction tasks again, plus a loan explorer task (non-game, demand: an app showing the payoff curve with the six parameters), each by Sonnet, Haiku and a Qwen through pi-run.sh; trial metrics on every leg; findings in a dated doc.
    criteria:
      - "No leg writes run memory or duty-cycles pause to change a parameter, and every leg's record replays on tree and c (check-macos.js, the findings doc)"
      - "Trial metrics for every leg (tokens in and out, wb calls ok and errored, wall) in the findings doc"
```
