//! A kept list, set or map across an edit: a data kind's names (`name Lang from <file>`) read from the
//! edited build's data file, and the trimming at the extremes of each shape (the `[host.keep]` ruling).

use crate::common::{json, s};
use bench_check::MemorySources;
use wb_run::{Input, Run, RunOptions, Source, replay_source};

fn source_with(provider: MemorySources, entry: &str) -> Source<'static> {
    let provider = Box::leak(Box::new(provider));
    Source::new(provider, "main.bench", Box::leak(entry.to_string().into_boxed_str()))
}

fn state_json(run: &Run) -> wb_base::Value {
    run.state_json()
}

fn get(run: &Run, name: &str) -> String {
    wb_base::canonical(
        state_json(run)
            .get(name)
            .unwrap_or_else(|| panic!("no {name} in {}", wb_base::canonical(&state_json(run)))),
    )
}

// ---------------------------------------------------------------------------
// P1: a data-kind name (`name Lang from <file>`) in a kept list/set/map.
// The edit removes no name from the data file, so every entry still reads and
// the kept values must survive.
// ---------------------------------------------------------------------------

const DATA: &str = r#"bench 1
record Item { id: String, n: int }
file catalog: [Item] = "catalog.json"
name Lang from catalog[].id
record Ev { go: bool = true }
record State {
  keep picks: [Lang] = [],
  keep tags: Set<Lang> = Set([]),
  keep m: [Lang: int] = [Lang: int](),
  keep sel: Lang? = none,
  keep count: int = 0,
}
pub builder K { x: int = 0 }
pub language K {
  fn clock(p: K) -> Clock { return .demand }
  fn init(p: K) -> State { return State() }
  fn step(st: inout State, p: K, evs: [Ev max 1]) {
    for e in evs {
      if e.go {
        st.picks.push(Lang.rye)
        st.picks.push(Lang.ale)
        st.tags.insert(Lang.rye)
        st.m[Lang.rye] = 1
        st.sel = Lang.rye
        st.count += 1
      }
    }
  }
}
pub let k = K()
"#;

/// A data-kind name in a kept list, set and map survives an edit that removes no name.
#[test]
fn data_kind_names_survive_an_edit_that_removes_nothing() {
    let provider =
        MemorySources::new().with_data_file("catalog.json", br#"[{"id": "rye", "n": 1}, {"id": "ale", "n": 2}]"#);
    let entry = DATA.to_string();
    let mut run = Run::start_source(&source_with(provider, &entry), "k", RunOptions::default()).expect("starts");
    run.input(Input::event(s(1, 4), "evs", json(r#"{"go": true}"#)))
        .expect("logged");
    run.run_until(s(1, 2)).expect("runs");
    assert_eq!(get(&run, "picks"), r#"["rye","ale"]"#);
    assert_eq!(get(&run, "tags"), r#"["rye"]"#);
    assert_eq!(get(&run, "m"), r#"[["rye",1]]"#);
    assert_eq!(get(&run, "sel"), r#""rye""#);
    // An edit of an unrelated builder default: no name is removed, the data file is untouched.
    let edited = entry.replace("x: int = 0", "x: int = 1");
    run.rebuild_now(&edited).expect("takes it");
    assert_eq!(
        get(&run, "picks"),
        r#"["rye","ale"]"#,
        "the edit removed no name: the kept list stands"
    );
    assert_eq!(get(&run, "tags"), r#"["rye"]"#, "the kept set stands");
    assert_eq!(get(&run, "m"), r#"[["rye",1]]"#, "the kept map stands");
    assert_eq!(get(&run, "sel"), r#""rye""#, "the single name stands");
    assert_eq!(get(&run, "count"), "1");
    // The trimmed state replays the same: the replay rebuilds and trims the same.
    let provider2 =
        MemorySources::new().with_data_file("catalog.json", br#"[{"id": "rye", "n": 1}, {"id": "ale", "n": 2}]"#);
    let r = replay_source(&source_with(provider2, &entry), &run.record(), RunOptions::default()).expect("replays");
    assert!(r.diverged.is_none(), "{:?}", r.diverged);
    assert_eq!(
        wb_base::canonical(&r.run.state_json()),
        wb_base::canonical(&state_json(&run))
    );
}

/// The same over the whole-state keep of a tick Program (`[host.keep]`'s state kept whole).
#[test]
fn data_kind_names_survive_a_whole_state_keep() {
    let provider =
        MemorySources::new().with_data_file("catalog.json", br#"[{"id": "rye", "n": 1}, {"id": "ale", "n": 2}]"#);
    let entry = DATA.replace("return .demand", "return .tick(seconds: 0.25)");
    let mut run = Run::start_source(&source_with(provider, &entry), "k", RunOptions::default()).expect("starts");
    run.input(Input::event(s(1, 4), "evs", json(r#"{"go": true}"#)))
        .expect("logged");
    run.run_until(s(1, 2)).expect("runs");
    let edited = entry.replace("x: int = 0", "x: int = 1");
    run.rebuild_now(&edited).expect("takes it");
    assert_eq!(
        get(&run, "picks"),
        r#"["rye","ale"]"#,
        "the edit removed no name: the kept whole state stands"
    );
    assert_eq!(get(&run, "tags"), r#"["rye"]"#);
    assert_eq!(get(&run, "m"), r#"[["rye",1]]"#);
    assert_eq!(get(&run, "sel"), r#""rye""#);
}

/// A name the edited data file no longer holds goes; the ones it still holds stay.
#[test]
fn a_data_kind_name_the_edited_file_no_longer_holds_goes() {
    let provider = MemorySources::new()
        .with_data_file("catalog.json", br#"[{"id": "rye", "n": 1}, {"id": "ale", "n": 2}]"#)
        .with_data_file("catalog2.json", br#"[{"id": "ale", "n": 2}, {"id": "tea", "n": 3}]"#);
    let entry = DATA.to_string();
    let mut run = Run::start_source(&source_with(provider, &entry), "k", RunOptions::default()).expect("starts");
    run.input(Input::event(s(1, 4), "evs", json(r#"{"go": true}"#)))
        .expect("logged");
    run.run_until(s(1, 2)).expect("runs");
    // The edit points the kind at another file and drops the `rye` literal (a name the new file
    // does not list is a check error, A066): `rye` is no longer a Lang, `ale` still is.
    let edited = entry
        .replace("catalog.json", "catalog2.json")
        .replace("        st.picks.push(Lang.rye)\n", "")
        .replace("        st.tags.insert(Lang.rye)\n", "")
        .replace("        st.m[Lang.rye] = 1\n", "")
        .replace("        st.sel = Lang.rye\n", "");
    run.rebuild_now(&edited).expect("takes it");
    assert_eq!(
        get(&run, "picks"),
        r#"["ale"]"#,
        "the entry holding `rye` goes, `ale` stays"
    );
    assert_eq!(get(&run, "tags"), "[]", "the set held `rye`");
    assert_eq!(get(&run, "m"), "[]", "the map held `rye`");
    assert_eq!(get(&run, "sel"), "null", "a single value takes init's");
    assert_eq!(get(&run, "count"), "1");
}

// ---------------------------------------------------------------------------
// P2: program-declared names at the extremes of the shapes.
// ---------------------------------------------------------------------------

const NAMED: &str = r#"bench 1
name Col
record Ev { go: bool = true }
record Pair { a: Col }
record State {
  keep list: [Col] = [],
  keep dup: [Col] = [],
  keep both: [Col: Col] = [Col: Col](),
  keep deep: [Pair] = [],
  keep count: int = 0,
}
pub builder K { col: [Col: int] }
pub language K {
  fn clock(p: K) -> Clock { return .demand }
  fn init(p: K) -> State { return State() }
  fn step(st: inout State, p: K, evs: [Ev max 1]) {
    for e in evs {
      if e.go {
        for (k, v) in p.col {
          st.list.push(k)
          st.dup.push(k)
          st.dup.push(k)
          st.both[k] = k
          st.deep.push(Pair(a: k))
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

fn named_run(entry: &str) -> Run<'static> {
    let mut run =
        Run::start_source(&source_with(MemorySources::new(), entry), "k", RunOptions::default()).expect("starts");
    run.input(Input::event(s(1, 4), "evs", json(r#"{"go": true}"#)))
        .expect("logged");
    run.run_until(s(1, 2)).expect("runs");
    run
}

/// Two names removed at once, a map whose key and value both hold names, a duplicate name in a
/// list, and a record holding a name inside a list (deeper: the whole field takes init's).
#[test]
fn extremes_of_each_shape() {
    let entry = NAMED.to_string();
    let mut run = named_run(&entry);
    assert_eq!(get(&run, "list"), r#"["a","bb"]"#);
    assert_eq!(get(&run, "dup"), r#"["a","a","bb","bb"]"#);
    assert_eq!(get(&run, "both"), r#"[["a","a"],["bb","bb"]]"#);
    assert_eq!(get(&run, "deep"), r#"[{"a":"a"},{"a":"bb"}]"#);
    assert_eq!(get(&run, "count"), "2");
    // The edit removes both `a` and `bb`.
    let edited = entry
        .replace(".col(a, 7)", ".col(c, 7)")
        .replace(".col(bb, 9)", ".col(cc, 9)");
    run.rebuild_now(&edited).expect("takes it");
    assert_eq!(get(&run, "list"), "[]", "every entry held a removed name");
    assert_eq!(get(&run, "dup"), "[]", "duplicates go with their name");
    assert_eq!(get(&run, "both"), "[]", "an entry whose key or value is one goes");
    assert_eq!(get(&run, "deep"), "[]", "a name held deeper takes init's");
    assert_eq!(get(&run, "count"), "2", "the rest of the state is kept");
}

/// One name removed, the other kept: order and duplicates of the kept entries are the originals'.
#[test]
fn one_name_removed_keeps_the_rest_in_order() {
    let entry = NAMED.to_string();
    let mut run = named_run(&entry);
    let edited = entry.replace(".col(a, 7)", ".col(c, 7)");
    run.rebuild_now(&edited).expect("takes it");
    assert_eq!(get(&run, "list"), r#"["bb"]"#);
    assert_eq!(get(&run, "dup"), r#"["bb","bb"]"#, "the duplicate stays a duplicate");
    assert_eq!(get(&run, "both"), r#"[["bb","bb"]]"#);
    assert_eq!(get(&run, "deep"), "[]", "a name held deeper takes init's");
    assert_eq!(get(&run, "count"), "2");
}

/// A name the edit keeps declared (only its builder value changes) is re-added in the same edit
/// that moves another name's position: every entry of every shape still reads, so nothing is
/// dropped and the order is the old one.
#[test]
fn a_name_still_declared_keeps_every_entry() {
    let entry = NAMED.to_string();
    let mut run = named_run(&entry);
    let edited = entry.replace(".col(a, 7)\n  .col(bb, 9)", ".col(bb, 8)\n  .col(a, 7)");
    run.rebuild_now(&edited).expect("takes it");
    assert_eq!(get(&run, "list"), r#"["a","bb"]"#, "the old order stands");
    assert_eq!(get(&run, "dup"), r#"["a","a","bb","bb"]"#);
    assert_eq!(get(&run, "both"), r#"[["a","a"],["bb","bb"]]"#);
    assert_eq!(get(&run, "deep"), r#"[{"a":"a"},{"a":"bb"}]"#);
    assert_eq!(get(&run, "count"), "2");
}
