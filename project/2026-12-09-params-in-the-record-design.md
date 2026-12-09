# Params in the record: design (leaf io4G2y, issue EWZCld)

Design only; no code. Written by rec79 from a read of `crates/wb-run/src/{log,replay,run/read,workbench/record,workbench/replay}.rs`, `crates/wb-core/src/session_run/log.rs` and the two replay commands. Nothing was built or run.

## The defect

A replay compares hashes of the state (`init`, each step, each landed rebuild's `init`). A param that no state hook reads (a `text` hook, a view, a Control's label) leaves every hash alone, so a replay on a workbench whose default for that param differs answers "ok" though what the person saw differs. Red probe: `crates/wb-run/tests/it/js_defects_timeline.rs`, `red_probe_a_replay_on_a_different_param_default_diverges_though_no_state_reads_it` (ignored; `GAIN_IN_TEXT_ONLY` reads `gain` in `text` only).

Which workbenches this serves besides DMG and fields (the founding examples): the Lens Bench (`examples/lens-bench/lens-bench.bench` declares `fnumber` and `objdist`, the latter `curve: .log, unit: "mm"`; a param a view draws, such as an aperture, but not its state, is exactly this case) and the FM synth (`examples/fm-synth`: a param a view or `text` shows, such as a display scale or a meter's range, rather than one the voice state integrates). I did not check which hooks read which param in those files; the reasoning needs only that such a param can exist, which the probe shows. The fix has no vocabulary in it: it records whatever top-level `Param<f64>` / `Param<int>` the build declares (`Run::params()`, `ParamInfo`), by name.

## Premises checked

- Params change in a run only by a logged `Param` input or by a rebuild (a new text's defaults; "a param the run set survives a rebuild", README Decisions). A replay reproduces both from the log, rebuild text included. So **what the record lacks is only the params as the run's build had them before any input** (the start values), plus, for a run whose rebuilds read package files the replaying folder may have changed, the values after each landed rebuild.
- A rewind does not compare to a record: `Run::rewind` restores the checkpoint's params (README) and nothing reads a `RunRecord` there. The brief says a rewind "replays and checks"; the only comparers are `replay` / `replay_source` (`crates/wb-run/src/replay.rs`, `divergence`) and `replay_workbench[_source]` (`crates/wb-run/src/workbench/replay.rs`, `compare`), called by `bench_play.rs` (~l.139-162) and `wb_play.rs` (`replay_record`, ~l.171-284). The timeline property tests (`tests/it/timeline.rs`) replay records taken after rewinds; they are the rewind's coverage.
- The worker relay log (`crates/wb-core/src/session_run/log.rs`: `start_entry`, `start_of`, `entry_of`, `input_of`, read by `session_run.rs` `recover`/`replay_slice` and written by `log_tail`) is **not compared to anything**. Its `START` entry carries the text the run opened on, and a recovery replays inputs against that text and the job's files. The text is the carrier of the defaults there, so nothing is lost and **the relay log needs no change** (see Option notes). `wb play log=` (`headless/book_verbs.rs` `play`) reads a `RunLog` and compares nothing either.
- The wasm replay (`crates/wb-run/examples/wasm_replay.rs`) compiles `tests/seeded/mod.rs` and `tests/composed/mod.rs` and prints text made of hashes, the final text and a "replay: same hashes" verdict; it never prints the record's JSON. A new record key changes no golden (`tests/golden/*`), only the code in the wasm build, which already calls `record()`, `to_text()`, `from_json` and `replay`; no floats are formatted outside `wb_base::canonical`, which the record already uses.

## Where records are read and written

| What | File and function |
|---|---|
| `RunRecord` made | `crates/wb-run/src/run/read.rs` `Run::record` |
| `RunRecord` written / read | `crates/wb-run/src/log.rs` `RunRecord::to_json`, `to_text`, `from_json` |
| `RunRecord` compared | `crates/wb-run/src/replay.rs` `replay`, `replay_source`, `finish`, `divergence` |
| `RunRecord` hosts | `crates/wb-core/src/live/query.rs` `record` (page, `wb record`: `headless/exec.rs` `record`); `crates/wb-commands/src/bench_play.rs` (read ~l.102, write ~l.270) |
| `WorkbenchRecord` made | `crates/wb-run/src/workbench.rs` `WorkbenchRun::record`; the host adds `versions` in `crates/wb-core/src/live_bench/query.rs` `LiveBench::record` (`live_bench.rs` `record_versions`) |
| `WorkbenchRecord` written / read | `crates/wb-run/src/workbench/record.rs` `to_json`, `to_text`, `from_json` |
| `WorkbenchRecord` compared | `crates/wb-run/src/workbench/replay.rs` `replay_workbench`, `replay_workbench_source`, `finish`, `compare` |
| `WorkbenchRecord` hosts | `crates/wb-commands/src/wb_play.rs` (read ~l.126, replay `replay_record`, write ~l.398) |
| Relay log | `session_run/log.rs` (unchanged); `RunLog` JSON (`log.rs` `RunLog::to_json`) is unchanged: params belong to the record, as `init` does |
| wasm | `examples/wasm_replay.rs` over `tests/seeded`, `tests/composed` (no change; golden text does not include the record) |

## Options

All three follow 343d2b05's pattern: a new field is written only when present, an old record lacks it and reads as "not recorded, not compared", and writes back byte-identically.

### A. Start params by name (recommended core)

`RunRecord` gains `params: Option<Vec<(String, Value)>>`: each top-level param's value as the run's first build had it, before any input, in file order, written as `"params": {"gain": 3, ...}` (canonical JSON sorts keys; the values are `bench_eval::json::val_to_json` of `Run::param_value`). `None` writes no key. `WorkbenchRecord` gains the same per part: `"params": {"<part>": {"<name>": value}}`.

- Captured once in `Run::start`/`start_source` (a new field, say `start_params`, set after the first build, never touched by rebuild, rewind or `restore`, so a branch and a keeping rewind record the same). `Run::record` copies it.
- Compare: before everything else in `divergence` (a param difference is the root cause of a later hash difference, so naming it first is the better message). The replay's own `start_params` against the record's: first name that differs, or is missing on one side.
- Cost: bytes per param = name + value + ~6 (`"gain":3,`); a 50-param workbench is about 1.5 KB once per record. **Per input: 0. Per checkpoint: 0.** A run with no params writes no key (the omit-when-empty rule below).
- Gap: a rebuild whose new build reads package files that changed in the replaying folder (not in `versions`, which carries only files that differ from those the run opened with) gets its defaults from the replaying files; A does not see that. B closes it.

### B. A: plus a params hash per landed rebuild (recommended)

Add `rebuildParams: Option<Vec<hash>>` beside `rebuildInits` (same order, same length, one entry per landed rebuild): sha256 of the canonical JSON of the whole `{name: value}` object of the params in force after that rebuild lands (the run's set values included; they replay from the log anyway). Compared next to `rebuild_inits`. The message cannot name the param (a hash), but names the rebuild: "the params in force after the rebuild at T differ". 64 hex digits + quotes + comma = 67 bytes per landed rebuild, the same as `rebuildInits`. **A drag logs a rebuild per preview**, so a 200-move drag adds 13 KB, not the 300 KB full values would (this is why the full object is not repeated). No per-input cost for param inputs (they are in the log); no per-step cost (params cannot change at a step except by input).

Why not hash every step: params in force at a step are a pure function of start params, the log and the rebuilds; checking them at each step adds 67 bytes x steps (a 60 Hz run: 4 KB/s) to learn nothing A+rebuild marks do not.

### C. Start hash only

`paramsHash`: 67 bytes once, constant in the number of params. Rejected: the message cannot say which param or what its value was, which is the whole use of the diagnostic for a person looking at "the lens's f-number differs"; and A's cost is small. Passed over.

### Recommendation

**B** (A plus the per-rebuild hash). If the build must be small, build A first and file the rebuild hash as its own leaf; the format change for it is the same one-key pattern, so it can follow without another migration.

## Compatibility rules (old records read and write back byte-identically)

- `params` and `rebuildParams` are written only when `Some` and non-empty. A record that lacks `params` reads as `None`: not compared. A record with a `params` key writes it back as read.
- **Careful: the existing `rebuildInits` does not satisfy this.** `RunRecord::to_json` always writes `"rebuildInits": null` for `None`, so a record written before the marks reads and writes back with a new `null` key (read: `from_json`, `None | Some(Null) => None`). Do not copy that; omit the key for `None`. Whether to fix `rebuildInits` too (an old record then round-trips) is a separate small change, and an existing test may pin the null: check `tests/it/replay.rs`/`rebuild.rs` for `rebuildInits` before changing it. I did not run anything to confirm no test does.
- A new record for a Program with no params: write no key. The tradeoff: a replaying Program that gained a param the record's lacks goes unseen (no `params` to compare). It is an edit to the Program itself, which usually reaches state; accepting it keeps old and empty records identical. Alternative if that gap matters: write `"params": {}` for a new record with none (distinguishable from an old record's absence); it costs 12 bytes per record and breaks nothing, since old records still lack the key. **Recommend writing `{}` for new records**, so a replay can say "the replay has a param `gain` the record does not".
- `Input::to_json` and `RunLog` JSON stay as they are; the relay log stays as is. Old readers (pre-change binaries) ignore unknown keys? `RunRecord::from_json` reads named keys only and does not refuse extra ones; a new record loads in an old build without the check.
- A hand-edited record with a malformed `params` (not an object, a value that is not a number) is refused at `from_json` as the others are: `$.params: expected an object of numbers`.

## What a replay says

Existing code: **N005** ("A replay diverged: a state hash differs at an instant, the instants differ, or the run stopped elsewhere", `crates/wb-run/src/codes.rs`). Reuse it; every consumer (`bench_play`, `wb_play`) already treats an N005 as "the source changed since the record was written, or the record was edited", which is true here. Widen the `CODES` title (and the README's Codes row) to "...or a param's value at the start (or after a rebuild) differs". No new code: a code keeps one meaning, and this is the same fact (the replay is not of the same run). Messages:

- `the param `gain` is 1 in the replay and 3 in the record` (value shown with `canonical`); `the replay has a param `x` the record lacks`; `the record has a param `x` the replay lacks`. `t` is `None`. In a workbench: `part `lens`: ...`.
- `the params in force after the rebuild at <T> differ` (B), where the n-th landed rebuild's stamp is known from the replay's `build_events()`.

Order inside `divergence`: params, then `init`, then rebuild marks, as now. This changes which message an existing test sees first only when its replay has a different param default; the red probe's sibling ("EWZCld ... when the param reaches the state", `js_defects_timeline.rs` ~l.65) must be rerun and may need its message assertion updated (explain if so).

## The build, red first

1. `crates/wb-run/tests/it/js_defects_timeline.rs`: un-ignore the red probe; it must fail before the code (it does: ok today).
2. New `tests/it/params_record.rs` (add `mod params_record;` to `tests/it/main.rs`):
   - a replay on a different default for a param read only by `text` diverges, N005, message names `gain`, the two values, with `t == None`;
   - same for a param read only by a view-shaped hook in a composed run (use the workbench fixtures in `tests/composed/mod.rs`; a part named in the message);
   - the same default replays `ok`;
   - a param that an input sets and a replay with a different default: still diverges (start values compared, not the later ones);
   - a record round-trips: `from_json(to_text())` equals the record; a record **without** `params` (build the JSON by hand, or strip the key from a fresh one) loads, replays with no complaint even on a different default (not compared), and `to_text` of the loaded record has no `params` key and equals the original bytes (this fails today for `rebuildInits`: it adds `null`; write it as a test of the whole old record bytes, so it is red first only if the fixture predates the build; use a golden file under `tests/golden/` of an old-format record);
   - a malformed `params` is refused at `from_json`;
   - the replaying Program has an extra or missing param: both messages;
   - a Program with no params writes `"params": {}` (per the recommendation) and a replay on a Program that gained one diverges;
   - rewind: a dropping rewind then `record()` has the start params unchanged; a keeping rewind too; the record replays;
   - after a build-time-param rebuild (`Cause::Param`, which runs `init` again) the start params are still the first build's (not the rebuilt), and the run replays;
   - B: `rebuildParams` has one entry per landed rebuild (not per failed or same-key one, as `rebuildInits`), differs when a rebuild under changed package files changes a default the record cannot hold in `versions`, a 200-preview drag adds 200 x 67 bytes (assert the count, not bytes), and a record without it is not compared;
   - the engines: a record made on `Tree` replays on `Lir`/`Wasm` with the same params (`tests/it/engines.rs` style).
3. `crates/wb-run/src/log.rs` unit test: `RunRecord` JSON golden of an old record (pre-params) round trips byte for byte.
4. `crates/wb-run/tests/it/workbench.rs`: the camera and survey records carry `params` per part in `record()`, and `replay_workbench_source` across a rebuild stays ok.
5. `crates/wb-core/tests/it/`: `session_bench.rs`-style leg: a page-made record (`LiveBench::record`, `Live::record`) carries params; a `wb play --replay` of it on a changed default diverges and prints the new message (`wb-commands` tests for `wb_play`/`bench_play`: the CLI exits as for N005).
6. Wasm: rebuild `examples/wasm_replay.rs` and rerun `tests/wasm/replay.test.mjs`; goldens unchanged (they hold no record text). The seeded golden does not move: the hashes do not change.
7. Docs: `crates/wb-run/README.md` (record format, Codes N005 row, a Decisions bullet naming the passed-over options), `project/` links.

## Interaction with mem79 (package-file Versions)

mem79 changes how `LiveBench` stores package-file `Version`s (`live_bench.rs` `Version`, `hold`, `record_versions`) and `source.rs`. This design leaves `WorkbenchRecord.versions` as it is and adds its fields in the run (`WorkbenchRun::record`, `Run::record`), not in the host, so there is no overlap in `LiveBench::record` except that both touch the same function's neighbors. One dependency to keep: B's `rebuildParams` hashes the build's params after a rebuild built against a version (`Input::rebuild_in`'s `name`); a replay builds that version from `record.versions` over the replaying folder's files, so if mem79 changes what a `RecordVersion` holds (only differing files today), B's drift detection (files not in `versions` read from the replaying folder) is where it matters: tell the builder of this design if `versions` starts holding every file, because then B's per-rebuild mark would be redundant with replaying them exactly and the gap in A would close by itself.

## Decisions taken, and when to pick another

- **Reuse N005**, not a new code. Pick a new code if a host needs to tell "different params" from "different state" without reading the message (a UI that offers "adopt the record's params").
- **Names at start, hash per rebuild.** Pick C if records must stay tiny regardless of param count (hundreds of params).
- **Write `"params": {}` for a Program with no params.** Pick omission if byte-for-byte equality with records of a build before this one matters for new programs too.
- **Params compared before `init`.** Pick the old order if a tool relies on "init differs" being the first message.
- Not designed: params a view reads from outside the Program (the page's own Controls state, a book's text), and any param kind other than top-level `Param<f64>`/`Param<int>`.
