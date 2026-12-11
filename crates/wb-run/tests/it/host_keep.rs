//! HOST.md `[host.keep]`: an edit that runs `init` again gives each `keep` field whose name and type it did not change
//! its old value, a `Blob` included, on every engine, so a replay of a log that spans the edit lands on the same states.
//! A rewind is not an edit, and nothing is written to a store.

use crate::common::{c_backend, json, s};
use bench_check::MemorySources;
use bench_rt::blob;
use wb_run::{EngineKind, Input, Later, Run, RunOptions, Source, replay_source};

const ENGINES: [EngineKind; 4] = [EngineKind::Tree, EngineKind::Ir, EngineKind::Lir, EngineKind::C];

/// A reader of files on `clock`: `scale` is `init`'s own, so it shows that `init` ran; `plain` is unmarked.
const SHEET: &str = "bench 1
use host { File, Blob, asText }
record Stats { n: int = 0 }
record State {
  keep blob: Blob? = none,
  keep name: String = \"\",
  keep inner: Stats = Stats(),
  out size = inner.n,
  keep tags: [String] = [],
  keep mark: int in 0...9 = 0,
  plain: int = 0,
  scale: int = 0,
}
pub builder B { speed: int in 1...9 = 1 }
pub language B {
  fn clock(p: B) -> Clock { return CLOCK }
  fn init(p: B) -> State { return State(scale: p.speed) }
  fn step(st: inout State, p: B, files: [File max 2]) {
    for f in files {
      st.blob = f.blob
      st.name = f.name
      st.inner.n = int(f.blob.size)
      st.tags = (f.blob.asText() ?? \"\").split(\"\\n\")
      st.mark = 3
      st.plain = 7
    }
  }
}
pub let b = B()
";

fn sheet(clock: &str) -> String {
    SHEET.replace("CLOCK", clock)
}

/// The edit: another `init`.
fn faster(text: &str) -> String {
    text.replace("speed: int in 1...9 = 1", "speed: int in 1...9 = 2")
}

fn source(entry: &str) -> Source<'static> {
    let provider = Box::leak(Box::new(MemorySources::new()));
    Source::new(provider, "main.bench", Box::leak(entry.to_string().into_boxed_str()))
}

fn options(engine: EngineKind) -> RunOptions<'static> {
    RunOptions {
        engine,
        c: Some(c_backend()),
        ..RunOptions::default()
    }
}

fn file_json(name: &str, bytes: &[u8]) -> String {
    let (hash, size) = blob::put(bytes.to_vec());
    format!(r#"{{"name": "{name}", "media": "text/plain", "blob": {{"size": {size}, "hash": "{hash}"}}}}"#)
}

/// The run of `entry` after one pick at 1/4, run to 1/2.
fn picked(entry: &str, engine: EngineKind) -> Run<'static> {
    let mut run = Run::start_source(&source(entry), "b", options(engine)).expect("starts");
    assert_eq!(run.engine().used, engine, "{:?}", run.engine().reason);
    let f = file_json("notes.txt", b"a\nb");
    run.input(Input::event(s(1, 4), "files", json(&f))).expect("logged");
    run.run_until(s(1, 2)).expect("runs");
    run
}

fn state(run: &Run) -> String {
    wb_base::canonical(&run.state_json())
}

fn get(run: &Run, name: &str) -> String {
    wb_base::canonical(
        run.state_json()
            .get(name)
            .unwrap_or_else(|| panic!("no {name} in {}", state(run))),
    )
}

fn kept_values_are_there(run: &Run) {
    assert_eq!(get(run, "name"), r#""notes.txt""#);
    assert_eq!(get(run, "tags"), r#"["a","b"]"#);
    assert_eq!(get(run, "inner"), r#"{"n":3}"#);
    assert_eq!(get(run, "size"), "3", "the `out` field reads the value put back");
    assert!(
        get(run, "blob").contains(&wb_base::sha256_hex(b"a\nb")),
        "{}",
        state(run)
    );
    assert_eq!(get(run, "mark"), "3");
}

fn replays(run: &Run, entry: &str, engine: EngineKind) {
    let r = replay_source(&source(entry), &run.record(), options(engine)).expect("replays");
    assert!(r.diverged.is_none(), "{engine:?}: {:?}", r.diverged);
    assert_eq!(r.run.hashes(), run.hashes(), "{engine:?}");
    assert_eq!(state(&r.run), state(run), "{engine:?}");
}

#[test]
fn keep_fields_take_their_old_values_after_init_on_every_engine_and_the_log_replays_on_every_one() {
    let entry = sheet(".demand");
    let mut states = Vec::new();
    for engine in ENGINES {
        let mut run = picked(&entry, engine);
        run.rebuild_now(&faster(&entry)).expect("takes it");
        assert_eq!(get(&run, "scale"), "2", "init ran");
        assert_eq!(get(&run, "plain"), "0", "an unmarked field takes what init gave");
        kept_values_are_there(&run);
        for other in ENGINES {
            replays(&run, &entry, other);
        }
        states.push((state(&run), run.hashes().to_vec()));
    }
    assert!(states.windows(2).all(|w| w[0] == w[1]), "{states:?}");
}

#[test]
fn a_changed_type_and_a_new_field_take_inits_value_and_a_newly_marked_field_keeps_its_own() {
    let entry = sheet(".demand");
    let mut run = picked(&entry, EngineKind::Tree);
    let edited = faster(&entry)
        .replace("keep mark: int in 0...9 = 0", "keep mark: int in 0...20 = 1")
        .replace("plain: int = 0,", "keep plain: int = 0,\n  keep fresh: int = 9,");
    run.rebuild_now(&edited).expect("takes it");
    assert_eq!(get(&run, "mark"), "1", "another range is another type");
    assert_eq!(get(&run, "fresh"), "9", "a new field");
    assert_eq!(get(&run, "plain"), "7", "the edit that marks it keeps it");
    assert_eq!(get(&run, "name"), r#""notes.txt""#);
    replays(&run, &entry, EngineKind::Tree);
}

#[test]
fn a_renamed_keep_field_takes_inits_value() {
    let entry = sheet(".demand");
    let mut run = picked(&entry, EngineKind::Tree);
    run.rebuild_now(
        &faster(&entry)
            .replace("st.mark = 3", "st.title = 3")
            .replace("mark:", "title:"),
    )
    .expect("takes it");
    assert_eq!(get(&run, "title"), "0");
    assert_eq!(get(&run, "name"), r#""notes.txt""#);
}

#[test]
fn without_keep_inits_state_stands() {
    let entry = sheet(".demand").replace("keep ", "");
    let mut run = picked(&entry, EngineKind::Tree);
    run.rebuild_now(&faster(&entry)).expect("takes it");
    assert_eq!(get(&run, "name"), r#""""#);
    assert_eq!(get(&run, "blob"), "null");
    assert_eq!(get(&run, "size"), "0");
}

#[test]
fn a_tick_state_kept_whole_is_as_it_was_and_a_changed_state_type_keeps_the_marked_fields() {
    let entry = sheet(".tick(seconds: 0.25)");
    for engine in ENGINES {
        let mut run = picked(&entry, engine);
        run.rebuild_now(&faster(&entry)).expect("takes it");
        assert_eq!(get(&run, "plain"), "7", "{engine:?}: the whole state");
        assert_eq!(get(&run, "scale"), "1", "{engine:?}: no init");
        let wider = faster(&entry).replace("plain: int = 0,", "plain: int = 0,\n  spare: int = 5,");
        run.run_until(s(3, 4)).expect("runs");
        run.rebuild_now(&wider).expect("takes it");
        assert_eq!(get(&run, "spare"), "5");
        assert_eq!(get(&run, "scale"), "2", "{engine:?}: init ran");
        assert_eq!(get(&run, "plain"), "0", "{engine:?}");
        kept_values_are_there(&run);
        run.run_until(s(5, 4)).expect("runs on");
        replays(&run, &entry, engine);
    }
}

#[test]
fn a_rewind_is_no_edit_and_running_forward_again_makes_the_same_states() {
    let entry = sheet(".demand");
    let mut run = picked(&entry, EngineKind::Tree);
    run.rebuild_now(&faster(&entry)).expect("takes it");
    kept_values_are_there(&run);
    let (after, hashes) = (state(&run), run.hashes().to_vec());
    let end = run.t();
    run.rewind(s(1, 8), Later::Keep).expect("rewinds");
    assert_eq!(get(&run, "name"), r#""""#, "before the pick, init's");
    run.rewind(s(1, 4), Later::Keep).expect("rewinds");
    assert_eq!(get(&run, "scale"), "1", "before the edit");
    assert_eq!(get(&run, "name"), r#""notes.txt""#);
    run.run_until(end).expect("runs");
    assert_eq!(state(&run), after);
    assert_eq!(run.hashes(), hashes);
}

#[test]
fn a_kept_value_has_no_cap_and_is_written_to_no_store() {
    let entry = sheet(".demand");
    let mut run = Run::start_source(&source(&entry), "b", RunOptions::default()).expect("starts");
    let big = "x".repeat(300_000);
    run.input(Input::event(
        s(1, 4),
        "files",
        json(&file_json("big.txt", big.as_bytes())),
    ))
    .expect("logged");
    run.run_until(s(1, 4)).expect("runs");
    run.rebuild_now(&faster(&entry)).expect("takes it");
    assert_eq!(get(&run, "inner"), r#"{"n":300000}"#);
    assert!(state(&run).len() > 300_000);
    assert!(!run.keeps_values(), "no `persist` field");
    assert_eq!(run.take_kept(), None);
}

/// A param that build-time constants read builds the Program again and runs `init`.
const PARAM: &str = "bench 1
let boost = param(10, in: 0...99)
let base: int = boost.value * 3
record Add { n: int }
record State { keep total: int = 0, plain: int = 0, start: int = 0 }
pub builder B { x: int = 0 }
pub language B {
  fn init(p: B) -> State { return State(start: base) }
  fn step(st: inout State, p: B, adds: [Add max 2]) {
    for a in adds {
      st.total += a.n
      st.plain += a.n
    }
  }
}
pub let b = B()
";

#[test]
fn a_param_that_builds_the_program_again_keeps_the_marked_fields() {
    let mut run = Run::start_source(&source(PARAM), "b", RunOptions::default()).expect("starts");
    run.input(Input::event(s(1, 4), "adds", json(r#"{"n": 5}"#)))
        .expect("logged");
    run.input(Input::param(s(1, 2), "boost", json("20"))).expect("logged");
    run.run_until(s(1, 1)).expect("runs");
    assert_eq!(run.revision(), 2, "built again");
    assert_eq!(get(&run, "start"), "60", "init ran");
    assert_eq!(get(&run, "plain"), "0");
    assert_eq!(get(&run, "total"), "5");
    replays(&run, PARAM, EngineKind::Tree);
}

/// `persist` and `keep` on different fields: a kept value and a stored one both reach the new state.
#[test]
fn keep_and_persist_fields_both_reach_the_state_of_the_edit() {
    let entry = PARAM.replace("plain: int = 0", "persist plain: int = 0");
    let mut run = Run::start_source(&source(&entry), "b", RunOptions::default()).expect("starts");
    run.restore_kept(&json(r#"{"plain": 100}"#)).expect("read");
    run.input(Input::event(s(1, 4), "adds", json(r#"{"n": 5}"#)))
        .expect("logged");
    run.run_until(s(1, 4)).expect("runs");
    run.rebuild_now(&entry.replace("x: int = 0", "x: int = 1"))
        .expect("takes it");
    assert_eq!(get(&run, "plain"), "105");
    assert_eq!(get(&run, "total"), "5");
    replays(&run, &entry, EngineKind::Tree);
}

#[test]
fn an_edit_after_a_trap_keeps_the_same_on_every_engine() {
    let entry = sheet(".demand").replace(
        "st.plain = 7",
        "st.plain = 7\n      if st.plain > 0 && f.name == \"bad\" { st.plain = [int]()[0] }",
    );
    let mut states = Vec::new();
    for engine in ENGINES {
        let mut run = picked(&entry, engine);
        run.input(Input::event(s(3, 4), "files", json(&file_json("bad", b"z"))))
            .expect("logged");
        let _ = run.run_until(s(1, 1));
        assert!(run.stopped().is_some(), "{engine:?}");
        run.rebuild_now(&faster(&entry)).expect("takes it");
        assert!(run.stopped().is_none(), "{engine:?}");
        replays(&run, &entry, engine);
        states.push(state(&run));
    }
    assert!(states.windows(2).all(|w| w[0] == w[1]), "{states:?}");
}

/// No cap of its own either: a state grown past what one decoding may hold by default is still carried, by `keep` on a
/// demand clock and whole on a tick clock.
#[test]
fn a_value_larger_than_a_steps_cells_is_carried() {
    for (mark, clock) in [("keep ", ".demand"), ("", ".tick(seconds: 0.25)")] {
        let entry = format!(
            "bench 1
use host {{ File, asText }}
record State {{ {mark}texts: [String] = [] }}
pub builder B {{ x: int = 0 }}
pub language B {{
  fn clock(p: B) -> Clock {{ return {clock} }}
  fn init(p: B) -> State {{ return State() }}
  fn step(st: inout State, p: B, files: [File max 1]) {{
    for f in files {{ st.texts.push(f.blob.asText() ?? \"\") }}
  }}
}}
pub let b = B()
"
        );
        let mut run = Run::start_source(&source(&entry), "b", RunOptions::default()).expect("starts");
        let file = json(&file_json("big.txt", "y".repeat(4_000_000).as_bytes()));
        for i in 1..=3 {
            run.input(Input::event(s(i, 4), "files", file.clone())).expect("logged");
        }
        run.run_until(s(1, 1)).expect("runs");
        assert!(run.stopped().is_none(), "{:?}", run.stopped());
        run.rebuild_now(&entry.replace("x: int = 0", "x: int = 1"))
            .expect("takes it");
        assert!(state(&run).len() > 12_000_000, "{clock}: {}", state(&run).len());
    }
}

/// A name the edit no longer declares reads nothing, and a read by a name never fails (`[name.read]`).
const NAMED: &str = "bench 1
name Col
record Ev { go: bool = true }
record State { keep sel: Col? = none, keep picked: [Col] = [], keep count: int = 0, total: int = 0 }
pub builder B { col: [Col: int] }
pub language B {
  fn init(p: B) -> State { return State() }
  fn step(st: inout State, p: B, evs: [Ev max 1]) {
    for e in evs {
      if e.go {
        for (k, v) in p.col {
          st.sel = k
          st.picked.push(k)
          st.count += 1
        }
      } else {
        let s = st.sel
        if s != none { st.total = p.col[s] }
      }
    }
  }
}
pub let b = B()
  .col(a, 7)
";

/// `NAMED` after a pick of `a`, then edited so that `.col` declares `name` with 9.
fn named(engine: EngineKind, name: &str) -> Run<'static> {
    let mut run = Run::start_source(&source(NAMED), "b", options(engine)).expect("starts");
    run.input(Input::event(s(1, 4), "evs", json(r#"{"go": true}"#)))
        .expect("logged");
    run.run_until(s(1, 2)).expect("runs");
    let edited = NAMED.replace(".col(a, 7)", &format!(".col({name}, 9)"));
    run.rebuild_now(&edited).expect("takes it");
    run
}

#[test]
fn a_kept_name_the_edit_no_longer_declares_takes_inits_value_on_every_engine() {
    for engine in ENGINES {
        let mut run = named(engine, "c");
        assert_eq!(get(&run, "sel"), "null", "{engine:?}");
        assert_eq!(get(&run, "picked"), "[]", "{engine:?}");
        assert_eq!(get(&run, "count"), "1", "{engine:?}: the other fields are kept");
        run.input(Input::event(s(3, 4), "evs", json(r#"{"go": false}"#)))
            .expect("logged");
        run.run_until(s(1, 1)).expect("runs on");
        assert!(run.notes().iter().any(|n| n.message.contains("`sel`")), "{engine:?}");
        replays(&run, NAMED, engine);
    }
}

#[test]
fn a_kept_name_still_declared_is_carried() {
    // The same edit, keeping the name: `sel` and `picked` are carried as they were.
    let run = named(EngineKind::Tree, "a");
    assert_eq!(get(&run, "sel"), r#""a""#);
    assert_eq!(get(&run, "picked"), r#"["a"]"#);
}

/// A clocked Program whose state is kept whole loses the names the edit removed: a field holding one
/// takes init's value, with a note (N027), on every engine, and the log replays.
#[test]
fn a_state_kept_whole_holds_no_name_the_edit_removed() {
    let ticking = NAMED.replace(
        "pub language B {",
        "pub language B {\n  fn clock(p: B) -> Clock { return .tick(seconds: 0.25) }",
    );
    for engine in ENGINES {
        let mut run = Run::start_source(&source(&ticking), "b", options(engine)).expect("starts");
        run.input(Input::event(s(1, 4), "evs", json(r#"{"go": true}"#)))
            .expect("logged");
        run.run_until(s(1, 2)).expect("runs");
        run.rebuild_now(&ticking.replace(".col(a, 7)", ".col(c, 9)"))
            .expect("takes it");
        assert_eq!(get(&run, "sel"), "null", "{engine:?}: the field that no longer reads");
        assert_eq!(get(&run, "picked"), "[]", "{engine:?}: the list that no longer reads");
        assert_eq!(get(&run, "count"), "1", "{engine:?}: the rest of the state is kept");
        assert!(run.notes().iter().any(|n| n.message.contains("`sel`")), "{engine:?}");
        assert!(run.notes().iter().any(|n| n.message.contains("`picked`")), "{engine:?}");
        run.input(Input::event(s(3, 4), "evs", json(r#"{"go": false}"#)))
            .expect("logged");
        run.run_until(s(1, 1)).expect("no engine stops on a read by name");
        replays(&run, &ticking, engine);
    }
}

/// The bench program the entry rules are tested on: one state field per shape a kept value can hold, on
/// `CLOCK` so the same program serves a `.demand` and a clocked edit alike (`[host.keep]`). `Col` is a name
/// kind (`name Col`), so a state holds names, not records.
const KEPT: &str = r#"bench 1
name Col
record Ev { go: bool = true }
record State {
  keep cols: [Col] = [],
  keep tags: Set<Col> = Set([]),
  keep m: [Col: int] = [Col: int](),
  keep byval: [int: Col] = [int: Col](),
  keep nest: [[Col]] = [],
  keep sel: Col? = none,
  keep count: int = 0,
}
pub builder K { col: [Col: int] }
pub language K {
  fn clock(p: K) -> Clock { return CLOCK }
  fn init(p: K) -> State { return State() }
  fn step(st: inout State, p: K, evs: [Ev max 1], t: Time) {
    for e in evs {
      if e.go {
        for (k, v) in p.col {
          st.cols.push(k)
          st.tags.insert(k)
          st.m[k] = v
          st.byval[v] = k
          st.nest.push([k])
          st.sel = k
          st.count += 1
        }
      }
    }
  }
}
pub let k = K()
  .col(a, 7)
  .col(bb, 9)
"#;

/// A run on `engine` of `KEPT` on `clock`, with `a` and `bb` picked into the state.
fn kept_run(engine: EngineKind, clock: &str) -> Run<'static> {
    let entry = KEPT.replace("CLOCK", clock);
    let mut run = Run::start_source(&source(&entry), "k", options(engine)).expect("starts");
    run.input(Input::event(s(1, 4), "evs", json(r#"{"go": true}"#)))
        .expect("logged");
    run.run_until(s(3, 4)).expect("runs");
    run
}

/// The same run after an edit that renames the name `a` to `c`: the state's `"a"` no longer reads, and
/// `"bb"` still does.
fn kept_edited(engine: EngineKind, clock: &str) -> Run<'static> {
    let entry = KEPT.replace("CLOCK", clock).replace(".col(a, 7)", ".col(c, 7)");
    let mut run = kept_run(engine, clock);
    run.rebuild_now(&entry).expect("takes it");
    run
}

#[test]
fn a_kept_list_and_set_lose_only_the_entry_holding_a_name_the_edit_removed() {
    // The edit renames `a` to `c`, so the state's `"a"` no longer reads (a read by a name never fails,
    // `[name.read]`) and `"bb"` still does. Each shape keeps what still reads and drops the rest: the
    // owner's ruling (leaf `bp0D5e`).
    for engine in ENGINES {
        let run = kept_edited(engine, ".demand");
        assert_eq!(get(&run, "cols"), r#"["bb"]"#, "{engine:?}: a list keeps the rest");
        assert_eq!(get(&run, "tags"), r#"["bb"]"#, "{engine:?}: a set keeps the rest");
        assert_eq!(get(&run, "m"), r#"[["bb",9]]"#, "{engine:?}: a map keeps the rest");
        assert_eq!(
            get(&run, "byval"),
            r#"[[9,"bb"]]"#,
            "{engine:?}: a map valued by a name keeps the rest"
        );
        assert_eq!(get(&run, "nest"), "[]", "{engine:?}: a name held deeper takes init's");
        assert_eq!(
            get(&run, "sel"),
            r#""bb""#,
            "{engine:?}: a single value that still reads is carried"
        );
        assert_eq!(get(&run, "count"), "2", "{engine:?}: the rest of the state is kept");
        // The run says which fields lost entries, one note each.
        assert!(
            run.notes().iter().filter(|n| n.message.contains("no longer")).count() >= 3,
            "{engine:?}: the run says which fields lost entries"
        );
        // The trimmed state replays the same on every engine.
        replays(&run, &KEPT.replace("CLOCK", ".demand"), engine);
    }
}

#[test]
fn a_kept_entry_holding_a_name_still_declared_is_carried() {
    // The same shape edited with a name it still declares: every entry's name still reads, so nothing is
    // dropped and the state is the old one, on every engine.
    for engine in ENGINES {
        let mut run = kept_run(engine, ".demand");
        run.rebuild_now(&KEPT.replace("CLOCK", ".demand").replace(".col(a, 7)", ".col(a, 8)"))
            .expect("takes it");
        assert_eq!(get(&run, "cols"), r#"["a","bb"]"#, "{engine:?}: nothing is dropped");
        assert_eq!(
            get(&run, "m"),
            r#"[["a",7],["bb",9]]"#,
            "{engine:?}: nothing is dropped"
        );
        assert_eq!(get(&run, "nest"), r#"[["a"],["bb"]]"#, "{engine:?}: nothing is dropped");
        assert_eq!(
            get(&run, "byval"),
            r#"[[7,"a"],[9,"bb"]]"#,
            "{engine:?}: nothing is dropped"
        );
        assert_eq!(get(&run, "count"), "2", "{engine:?}");
        replays(&run, &KEPT.replace("CLOCK", ".demand"), engine);
    }
}

/// A kept map whose values are the ones JSON treats specially — a non-finite float, an `i64` past
/// 53 bits, `Bytes`, a `Blob` — and a `-0.0` that canonical JSON keeps as `-0`: an edit that
/// removes one name drops only that entry, and every entry that stays is the original value,
/// untouched (the review finding on leaf `bp0D5e`).
const TRICKY: &str = r#"bench 1
use host { File, Blob }
name Col
record Ev { go: bool = true }
record State {
  keep m: [Col: f64] = [Col: f64](),
  keep big: [Col: i64] = [Col: i64](),
  keep bs: [Col: Bytes] = [Col: Bytes](),
  keep bl: [Col: Blob] = [Col: Blob](),
  keep count: int = 0,
}
pub builder K { fl: [Col: f64], bg: [Col: i64] }
pub language K {
  fn clock(p: K) -> Clock { return .demand }
  fn init(p: K) -> State { return State() }
  fn step(st: inout State, p: K, evs: [Ev max 1], files: [File max 2]) {
    for e in evs {
      if e.go {
        for (k, v) in p.fl {
          st.m[k] = v
          st.bs[k] = Bytes(count: 3)
          st.bl[k] = files[0].blob
          st.count += 1
        }
        for (k, v) in p.bg {
          st.big[k] = v
        }
      }
    }
  }
}
pub let k = K()
  .fl(a, nan)
  .fl(bb, -0.0)
  .fl(cc, inf)
  .bg(d, 1)
  .bg(e, 9223372036854775807)
"#;

#[test]
fn a_kept_map_of_json_tricky_values_keeps_every_entry_that_stays_untouched() {
    let entry = TRICKY;
    let edited = entry
        .replace(".fl(a, nan)", ".fl(c, nan)")
        .replace(".bg(d, 1)", ".bg(f, 1)");
    let f = file_json("notes.txt", b"a\nb");
    let sha = wb_base::sha256_hex(b"a\nb");
    let blob = format!(r#"{{"hash":"{sha}","size":"3"}}"#);
    let mut states = Vec::new();
    for engine in ENGINES {
        let mut run = Run::start_source(&source(entry), "k", options(engine)).expect("starts");
        assert_eq!(run.engine().used, engine, "{:?}", run.engine().reason);
        run.input(Input::event(s(1, 4), "files", json(&f))).expect("logged");
        run.input(Input::event(s(1, 4), "evs", json(r#"{"go": true}"#)))
            .expect("logged");
        run.run_until(s(1, 2)).expect("runs");
        // The tricky values are in the state, each as the kit's JSON spells it.
        assert_eq!(get(&run, "m"), r#"[["a","nan"],["bb",-0],["cc","inf"]]"#, "{engine:?}");
        assert_eq!(
            get(&run, "big"),
            r#"[["d","1"],["e","9223372036854775807"]]"#,
            "{engine:?}"
        );
        assert_eq!(
            get(&run, "bs"),
            r#"[["a",[0,0,0]],["bb",[0,0,0]],["cc",[0,0,0]]]"#,
            "{engine:?}"
        );
        assert_eq!(
            get(&run, "bl"),
            format!(r#"[["a",{blob}],["bb",{blob}],["cc",{blob}]]"#),
            "{engine:?}"
        );
        assert_eq!(get(&run, "count"), "3", "{engine:?}");
        // The edit removes the name `a`: only the entries under it go.
        run.rebuild_now(&edited).expect("takes it");
        assert_eq!(
            get(&run, "m"),
            r#"[["bb",-0],["cc","inf"]]"#,
            "{engine:?}: a `-0.0` survives as `-0` and an `inf` as itself"
        );
        assert_eq!(
            get(&run, "big"),
            r#"[["e","9223372036854775807"]]"#,
            "{engine:?}: an `i64` past 53 bits survives as digits"
        );
        assert_eq!(
            get(&run, "bs"),
            r#"[["bb",[0,0,0]],["cc",[0,0,0]]]"#,
            "{engine:?}: `Bytes` survive"
        );
        assert_eq!(
            get(&run, "bl"),
            format!(r#"[["bb",{blob}],["cc",{blob}]]"#),
            "{engine:?}: a `Blob` survives"
        );
        assert_eq!(get(&run, "count"), "3", "{engine:?}");
        assert!(
            run.notes().iter().filter(|n| n.message.contains("no longer")).count() >= 4,
            "{engine:?}: each field that lost an entry is noted"
        );
        replays(&run, entry, engine);
        states.push(state(&run));
    }
    assert!(states.windows(2).all(|w| w[0] == w[1]), "{states:?}");
}
