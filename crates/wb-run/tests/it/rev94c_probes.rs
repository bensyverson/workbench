//! rev94c: the C engine's held reads, drops and joined writes against the tree walker, over a state
//! of many pages with shared and churned blocks, read at odd moments.

use crate::common::{c_backend, checked, json, s};
use crate::parity;
use wb_run::{EngineKind, Input, Later, Run, RunOptions};

const CHURN: &str = r#"
union Ev { add(n: int), cut, name(t: String), copy, boom, clear }
record Row { label: String = "", xs: [int] = [int](), tag: String? = none }
pub builder B { }
record State {
  out n: int = 0,
  big: [int] = [int](),
  rows: [Row] = [Row](),
  keep: [Row] = [Row](),
  m: [String: int] = [String: int](),
  words: [String] = [String](),
  last: String = ""
}
pub language B {
  fn clock(p: B) -> Clock { return .tick(seconds: 0.25) }
  fn init(p: B) -> State { return State() }
  fn step(st: inout State, p: B, evs: [Ev max 8]) {
    st.n += 1
    for i in 0..<700 { st.big.push(st.n * 1000 + i) }
    var r = Row(label: "row {st.n}")
    for i in 0..<(st.n % 7) { r.xs.push(i + st.n) }
    if st.n % 3 == 0 { r.tag = "t{st.n}" }
    st.rows.push(r)
    st.words.push("w{st.n % 11}")
    st.m["k{st.n % 13}"] = st.n
    if st.n % 4 == 0 { st.keep = st.rows }
    if st.n % 4 == 2 { st.rows[0].xs.push(st.n) }
    if st.n % 9 == 0 { st.rows = [Row]() }
    if st.n % 17 == 0 { st.big = [int]() }
    for e in evs {
      match e {
        .add(n) => { st.n += n }
        .cut => { st.rows = [Row]()
            st.words = [String]() }
        .name(t) => { st.last = t
            st.words.push(t)
            st.m[t] = st.n }
        .copy => { st.keep = st.rows }
        .clear => { st.big = [int]()
            st.keep = [Row]() }
        .boom => { let empty = [int]()
            st.n = empty[3] }
      }
    }
  }
  fn text(st: State, p: B) -> String {
    var sum = 0
    for x in st.big { sum += x }
    var out = "n {st.n} big {st.big.count} {sum} rows {st.rows.count} keep {st.keep.count} {st.last}"
    for r in st.keep { out = "{out}|{r.label}:{r.xs.count}" }
    return out
  }
}
pub let b = B()
"#;

fn events() -> Vec<Input> {
    let mut v = Vec::new();
    for k in 1..60i64 {
        let t = (k * 3, 8);
        let (case, value) = match k % 6 {
            0 => ("add", r#"{"n": 2}"#.to_string()),
            1 => ("name", format!(r#"{{"t": "a long enough name number {k}"}}"#)),
            2 => ("copy", "null".to_string()),
            3 => ("cut", "null".to_string()),
            4 => ("clear", "null".to_string()),
            _ => ("name", r#"{"t": ""}"#.to_string()),
        };
        v.push(parity::ev(t, case, &value));
    }
    v
}

fn start(engine: EngineKind) -> Run<'static> {
    let options = RunOptions {
        engine,
        c: Some(c_backend()),
        ..RunOptions::default()
    };
    let mut run = Run::start(checked(CHURN), "b", options).unwrap();
    assert_eq!(run.engine().used, engine, "{:?}", run.engine().reason);
    for i in events() {
        run.input(i).unwrap();
    }
    run
}

fn seen(run: &mut Run) -> (String, String, Vec<String>) {
    (
        run.text().unwrap(),
        format!("{:?}", run.state_json()),
        parity::record_lines(run),
    )
}

#[test]
fn rev94c_reads_at_odd_moments_rewinds_and_replays_agree() {
    let mut tree = start(EngineKind::Tree);
    let mut c = start(EngineKind::C);
    for q in 1..=60i64 {
        let at = s(q, 2);
        tree.run_until(at).unwrap();
        c.run_until(at).unwrap();
        // not every read at every stop, so that what is held differs from stop to stop
        if q % 2 == 0 {
            assert_eq!(c.text().unwrap(), tree.text().unwrap(), "text at {q}/2");
        }
        if q % 3 == 0 {
            assert_eq!(c.state_json(), tree.state_json(), "state at {q}/2");
        }
        if q % 13 == 0 {
            let back = s(q / 3, 2);
            tree.rewind(back, Later::Keep).unwrap();
            c.rewind(back, Later::Keep).unwrap();
            assert_eq!(c.text().unwrap(), tree.text().unwrap(), "rewound from {q}/2");
            tree.run_until(at).unwrap();
            c.run_until(at).unwrap();
        }
    }
    assert!(tree.stopped().is_none(), "{:?}", tree.stopped());
    assert_eq!(seen(&mut c), seen(&mut tree));
}

#[test]
fn rev94c_hash_at_the_end_only_agrees() {
    let mut lines = Vec::new();
    for engine in [EngineKind::Tree, EngineKind::Lir, EngineKind::C] {
        let options = RunOptions {
            engine,
            c: Some(c_backend()),
            hash_every: wb_run::HashEvery::End,
            ..RunOptions::default()
        };
        let mut run = Run::start(checked(CHURN), "b", options).unwrap();
        for i in events() {
            run.input(i).unwrap();
        }
        run.run_until(s(23, 1)).unwrap();
        lines.push((
            run.text().unwrap(),
            format!("{:?}", run.state_json()),
            format!("{:?}", run.record().hashes),
        ));
    }
    assert_eq!(lines[1], lines[0]);
    assert_eq!(lines[2], lines[0]);
}

#[test]
fn rev94c_traps_and_cut_budgets_agree() {
    let mut inputs: Vec<Input> = events().into_iter().take(20).collect();
    inputs.push(Input::event(s(8, 1), "boom", json("null")));
    let script = parity::Script {
        program: "b",
        inputs,
        until: (10, 1),
    };
    let host = parity::Host {
        others: &[EngineKind::Lir, EngineKind::C],
        compiler: None,
        c: Some(c_backend()),
    };
    let stopped = parity::same_on_all(host, checked(CHURN), &script).unwrap_or_else(|e| panic!("{e}"));
    assert!(stopped >= 1);
}

/// The child goes after its nth call; the large state is then partly held and partly gone. Every read (state, hash,
/// text) and a rewind give the tree's, or the step says N004.
#[test]
#[ignore = "prerelease"]
fn timed_rev94c_a_child_lost_with_part_of_a_large_state_held() {
    for n in [3, 30, 61, 95] {
        for read_first in [false, true] {
            let engine = bench_child::CEngine::discover()
                .unwrap()
                .cache_at(std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("wb-c"))
                .sabotage(bench_child::Sabotage::Exit(n));
            let options = RunOptions {
                engine: EngineKind::C,
                c: Some(&engine),
                hash_every: wb_run::HashEvery::End,
                ..RunOptions::default()
            };
            let mut c = Run::start(checked(CHURN), "b", options).unwrap();
            assert_eq!(c.engine().used, EngineKind::C);
            let tree_options = RunOptions {
                hash_every: wb_run::HashEvery::End,
                ..RunOptions::default()
            };
            let mut tree = Run::start(checked(CHURN), "b", tree_options).unwrap();
            for i in events() {
                c.input(i.clone()).unwrap();
                tree.input(i).unwrap();
            }
            // as far as the nth call goes without a further one
            let mut at = s(1, 4);
            for q in 1..=200i64 {
                let before = c.stopped().is_some();
                let r = c.run_until(s(q, 4));
                if read_first && q % 5 == 0 {
                    let _ = c.state_json();
                }
                if r.is_err() || before {
                    break;
                }
                at = s(q, 4);
                if q + 2 >= n as i64 {
                    break;
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(800));
            if c.stopped().is_none() {
                tree.run_until(at).unwrap();
                assert_eq!(
                    format!("{:?}", c.state_json()),
                    format!("{:?}", tree.state_json()),
                    "n {n} {read_first}"
                );
                // `text` is a call, not a read of the state: when the state read above was answered from what is
                // held, it is the first to find the child gone, says so, and the next read of the state makes it again
                if let Err(e) = c.text() {
                    assert_eq!(e.code, "N004", "{}", e.message);
                    c.rewind(at, Later::Keep).unwrap();
                    let _ = c.state_json();
                }
                assert_eq!(c.text().unwrap(), tree.text().unwrap(), "n {n} {read_first}");
                assert_eq!(
                    format!("{:?}", c.record().hashes),
                    format!("{:?}", tree.record().hashes),
                    "n {n} {read_first}"
                );
            }
            let back = s(1, 2);
            let _ = c.rewind(back, Later::Drop);
            tree.rewind(back, Later::Drop).unwrap();
            c.run_until(s(3, 1))
                .unwrap_or_else(|e| panic!("n {n} {read_first}: {e:?}"));
            tree.run_until(s(3, 1)).unwrap();
            assert_eq!(
                c.text().unwrap(),
                tree.text().unwrap(),
                "after rewind, n {n} {read_first}"
            );
        }
    }
}
