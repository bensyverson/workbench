//! rev53b's probes of 0ec701c0 (hooks lowered per Program). Each runs on both engines.

#[path = "package_common/mod.rs"]
mod package_common;

use bench_check::{MemorySources, check};
use bench_rt::{Outcome, Val};
use package_common::*;
use std::rc::Rc;

fn texts(rig: &mut Rig, nudges: &[Vec<f64>]) -> Vec<String> {
    let p = rig.p();
    let Outcome::Value(mut st) = rig.run("init", vec![p.clone()]).outcome else {
        panic!("init failed")
    };
    let mut out = Vec::new();
    for n in nudges {
        let events = Val::List(Rc::new(n.iter().map(|x| Val::F64(*x)).collect()));
        st = rig
            .run("step", vec![st.clone(), p.clone(), events])
            .inouts
            .into_iter()
            .next()
            .expect("state");
        let t = rig.run("text", vec![st.clone(), p.clone()]);
        out.push(format!("{:?}", t.outcome));
    }
    out
}

const MOD: &str = "record State { level: f64 }
pub builder Patch {
  title: String,
  curve: (f64) -> f64,
  soft: (f64) -> f64 = (x) => x * 0.5,
}
pub language Patch {
  fn init(p: Patch) -> State { return State(level: 1.0) }
  fn step(st: inout State, p: Patch, nudge: [f64 max 4]) {
    for n in nudge {
      st.level = p.soft(p.curve(st.level + n))
    }
  }
  fn text(st: State, p: Patch) -> String { return \"{p.name} {st.level}\" }
}
";

/// A function field left to its default in the builder (`soft: (f64) -> f64 = (x) => x * 0.5`) is
/// the Program's value there: a call reads the default lambda.
#[test]
fn a_function_field_left_to_its_default_is_called() {
    let progs = "use \"m.bench\" { Patch }
pub let a = Patch().title(\"a\").curve((x) => x + 1.0)
pub let b = Patch().title(\"b\").curve((x) => x + 1.0).soft((x) => x * 10.0)
";
    let mut got = Vec::new();
    for name in ["a", "b"] {
        let mut rig = Rig::source(progs, &[("m.bench", MOD)]);
        rig.name = name.to_string();
        if let Err(e) = rig.lowering("step") {
            panic!("{name} does not lower: internal={} {e}", e.internal);
        }
        got.push(texts(&mut rig, &[vec![1.0], vec![2.0, 3.0]]));
    }
    assert_eq!(got[0][0], "Value(Str(\"a 1.5\"))", "(1 + 1 + 1) * 0.5");
    assert_eq!(got[1][0], "Value(Str(\"b 30\"))", "(1 + 1 + 1) * 10");
}

const NEST: &str = "record State { level: f64 }
pub builder Layer {
  gain: f64 = 1.0,
  shape: (f64) -> f64,
}
pub builder Patch {
  title: String,
  curve: (f64) -> f64,
  layer: [Layer],
}
pub language Patch {
  fn init(p: Patch) -> State { return State(level: 1.0) }
  fn step(st: inout State, p: Patch, nudge: [f64 max 4]) {
    for n in nudge {
      st.level = p.curve(st.level + n) + p.layer[0].gain
    }
  }
  fn text(st: State, p: Patch) -> String { return \"{p.name} {st.level} {p.layer.count}\" }
}
";

/// A nested builder (a different type) is read for its data; a call of its function field is
/// refused, and the root's own call is not affected.
#[test]
fn a_nested_builders_function_field_call_is_refused_and_its_data_is_read() {
    let progs = "use \"m.bench\" { Patch, Layer }
pub let a = Patch().title(\"a\").curve((x) => x + 1.0).layer(Layer().gain(0.25).shape((x) => x * 7.0))
";
    let mut rig = Rig::source(progs, &[("m.bench", NEST)]);
    rig.name = "a".to_string();
    assert_eq!(
        texts(&mut rig, &[vec![1.0]])[0],
        "Value(Str(\"a 3.25 1\"))",
        "1 + 1 + 1 + 0.25"
    );
    let calling = NEST.replace("{p.layer.count}", "{p.layer[0].shape(1.0)}");
    let mut rig = Rig::source(progs, &[("m.bench", &calling)]);
    rig.name = "a".to_string();
    let e = rig.lowering("text").clone().expect_err("nested lambda");
    assert!(!e.internal && e.message.contains("nested builder"), "{e}");
}

const RECUR: &str = "record State { level: f64 }
pub builder Patch {
  title: String,
  curve: (f64) -> f64,
  sub: [Patch],
}
pub language Patch {
  fn init(p: Patch) -> State { return State(level: 1.0) }
  fn step(st: inout State, p: Patch, nudge: [f64 max 4]) {
    for n in nudge {
      st.level = p.sub[0].curve(st.level + n)
    }
  }
  fn text(st: State, p: Patch) -> String { return \"{p.name} {st.level}\" }
}
";

/// A builder that holds itself (`sub: [Patch]`): `p.sub[0].curve(x)` is the nested value's lambda,
/// not the Program's, so a call of a function field of that type is refused, not misread.
#[test]
fn a_recursive_root_builders_function_field_call_is_refused() {
    let progs = "use \"m.bench\" { Patch }
pub let a = Patch().title(\"a\").curve((x) => x + 1.0).sub(Patch().title(\"s\").curve((x) => x - 100.0))
";
    let mut rig = Rig::source(progs, &[("m.bench", RECUR)]);
    rig.name = "a".to_string();
    let e = rig
        .lowering("step")
        .clone()
        .expect_err("which lambda runs is decided at run time");
    assert!(!e.internal && e.message.contains("holds values of its own type"), "{e}");
    // What does not call a function field still lowers.
    assert!(rig.lowering("text").is_ok());
}

const OTHER: &str = "record State { level: f64 }
pub builder Patch {
  title: String,
  curve: (f64) -> f64,
}
pub let ref0 = Patch().title(\"ref\").curve((x) => x - 100.0)
pub language Patch {
  fn init(p: Patch) -> State { return State(level: 1.0) }
  fn step(st: inout State, p: Patch, nudge: [f64 max 4]) {
    let q = ref0
    for n in nudge {
      st.level = q.curve(st.level + n)
    }
  }
  fn text(st: State, p: Patch) -> String { return \"{p.name} {st.level}\" }
}
";

/// Another Program's value (`ref0`, a constant of the root's own type) read in a hook: its
/// `curve` is its own lambda, not the lowered Program's, so the read is refused, not misread.
#[test]
fn another_programs_value_read_in_a_hook_is_refused() {
    let progs = "use \"m.bench\" { Patch }
pub let a = Patch().title(\"a\").curve((x) => x + 1.0)
";
    let mut rig = Rig::source(progs, &[("m.bench", OTHER)]);
    rig.name = "a".to_string();
    let e = rig.lowering("step").clone().expect_err("another Program's lambda");
    assert!(!e.internal && e.message.contains("another Program"), "{e}");
    // The hooks that do not read it lower.
    assert!(rig.lowering("text").is_ok());
}

/// A Program's lambda that reads lists, maps and strings held by the file: both engines count alike.
#[test]
fn a_lambda_reading_file_collections_matches_the_tree() {
    let progs = "use \"m.bench\" { Patch }
let table: [f64] = [1.0, 2.0, 4.0]
let lut: [String: f64] = [\"a\": 3.0]
let label: String = \"zz\"
pub let a = Patch().title(\"a\").soft((x) => x).curve((x) => x * table[1] + f64(table.count) + (lut[\"a\"] ?? 0.0) + f64(label.chars.count))
pub let b = Patch().title(\"b\").soft((x) => x).curve((x) => table.map((t) => t * x).reduce(0.0, (s, v) => s + v))
";
    let mut got = Vec::new();
    for name in ["a", "b"] {
        let mut rig = Rig::source(progs, &[("m.bench", MOD)]);
        rig.name = name.to_string();
        got.push(texts(&mut rig, &[vec![1.0], vec![2.0, 3.0]]));
    }
    assert_eq!(got[0][0], "Value(Str(\"a 12\"))");
    assert_eq!(got[1][0], "Value(Str(\"b 14\"))");
}

const OPT: &str = "record State { level: f64 }
pub builder Patch {
  title: String,
  gain: f64 in 0...1 = 0.5,
  curve: (f64) -> f64,
}
pub language Patch {
  fn init(p: Patch) -> State { return State(level: p.gain) }
  fn step(st: inout State, p: Patch, nudge: [f64 max 4]) {
    let q = p.with(title: \"zz\")
    for n in nudge {
      st.level = q.curve(st.level + n) + p.gain
    }
  }
  fn text(st: State, p: Patch) -> String { return \"{p.name} {st.level} {p.title}\" }
}
";

/// `with` on a builder (its function fields omitted) and a ranged field, read by both engines alike.
#[test]
fn with_on_a_builder_and_a_ranged_field_match_the_tree() {
    let progs = "use \"m.bench\" { Patch }
pub let a = Patch().title(\"a\").curve((x) => x + 1.0)
";
    let mut rig = Rig::source(progs, &[("m.bench", OPT)]);
    rig.name = "a".to_string();
    let t = texts(&mut rig, &[vec![1.0], vec![2.0, 3.0]]);
    assert_eq!(t[0], "Value(Str(\"a 3 a\"))", "0.5 + 1 + 1, then + 0.5");
}

/// RED, to file: a function-valued field under an optional (`warp: ((f64) -> f64)?`) leaves the
/// whole builder type undefined, so every hook that touches `p` is refused, even `init`, which
/// reads only `p.gain`.
#[test]
#[ignore = "red probe for an optional function field refusing every hook of its builder"]
fn red_probe_optional_function_field_does_not_block_other_hooks() {
    let opt = OPT.replace(
        "  curve: (f64) -> f64,\n",
        "  curve: (f64) -> f64,\n  warp: ((f64) -> f64)?,\n",
    );
    let progs = "use \"m.bench\" { Patch }
pub let a = Patch().title(\"a\").curve((x) => x + 1.0)
";
    let mut rig = Rig::source(progs, &[("m.bench", &opt)]);
    rig.name = "a".to_string();
    assert!(rig.lowering("init").is_ok(), "init reads only p.gain");
}

const RANGE: &str = "record State { level: f64 in 0...1, n: int in 1...3 }
pub builder Patch {
  title: String,
  gain: f64 in 0...1 = 0.5,
  voices: int in 1...3 = 2,
}
pub language Patch {
  fn init(p: Patch) -> State { return State(level: p.gain, n: p.voices) }
  fn step(st: inout State, p: Patch, nudge: [f64 in 0...1 max 4]) {
    for n in nudge {
      st.level = n
    }
    st.n = st.n
  }
  fn text(st: State, p: Patch) -> String { return \"{p.name} {st.level} {st.n}\" }
}
";

/// A range lowers to its base type; neither engine checks a host's argument against it (the host
/// does), so an out-of-range value and `nan` pass through both alike.
#[test]
fn a_ranged_hook_input_is_held_to_its_range_by_neither_engine() {
    let progs = "use \"m.bench\" { Patch }
pub let a = Patch().title(\"a\")
";
    let mut rig = Rig::source(progs, &[("m.bench", RANGE)]);
    rig.name = "a".to_string();
    let t = texts(&mut rig, &[vec![0.25], vec![5.0], vec![f64::NAN]]);
    assert_eq!(t[0], "Value(Str(\"a 0.25 2\"))");
    assert_eq!(t[1], "Value(Str(\"a 5 2\"))");
}

const DATA: &str = "record Item { id: String, v: f64, tags: [String] }
record Cat { items: [Item] }
file cat: Cat = \"data/items.json\"
name Thing from cat.items[].id
record State { seen: [Thing: int], last: Thing?, total: f64 }
pub builder Patch {
  pick: Thing = .a,
  also: [Thing],
}
pub language Patch {
  fn init(p: Patch) -> State { return State(seen: [], last: none, total: p.pick.entry.v) }
  fn step(st: inout State, p: Patch, said: [String max 4]) {
    for s in said {
      let t = Thing(s)
      if t != none {
        let k = t ?? p.pick
        st.seen[k] = (st.seen[k] ?? 0) + 1
        st.last = t
        st.total += k.entry.v + f64(k.entry.tags.count)
        if k == p.pick { st.total += 100.0 }
      }
    }
  }
  fn text(st: State, p: Patch) -> String {
    var out = \"{p.name} {st.total}\"
    for (k, n) in st.seen { out += \" {k}={n}\" }
    for a in p.also { out += \" also {String(a)}:{a.entry.v}\" }
    return out
  }
}
";

fn run_said(rig: &mut Rig, said: Vec<&str>) -> String {
    let p = rig.p();
    let Outcome::Value(st) = rig.run("init", vec![p.clone()]).outcome else {
        panic!("init failed")
    };
    let said = Val::List(Rc::new(said.into_iter().map(s).collect()));
    let st = rig
        .run("step", vec![st, p.clone(), said])
        .inouts
        .into_iter()
        .next()
        .expect("state");
    format!("{:?}", rig.run("text", vec![st, p]).outcome)
}

/// `Thing(<text>)`, `.entry`, `==` and map keys of a data name kind, with texts that are, are not
/// and nearly are names: both engines agree, counts included.
#[test]
fn data_names_from_text_entries_and_keys_match_the_tree() {
    let progs = "use \"m.bench\" { Patch }
pub let one = Patch().pick(b).also(a).also(b)
pub let two = Patch()
";
    let json = "{\"items\":[{\"id\":\"a\",\"v\":1.5,\"tags\":[\"x\"]},{\"id\":\"b\",\"v\":2.5,\"tags\":[]}]}";
    for name in ["one", "two"] {
        let mut rig = Rig::source_data(progs, &[("m.bench", DATA)], &[("data/items.json", json)]);
        rig.name = name.to_string();
        let mut got = Vec::new();
        for said in [vec![], vec!["a", "zz", "b", "a"], vec!["", "B", "a "]] {
            got.push(run_said(&mut rig, said));
        }
        let want = match name {
            "one" => [
                "Value(Str(\"one 2.5 also a:1.5 also b:2.5\"))",
                "Value(Str(\"one 110 a=2 b=1 also a:1.5 also b:2.5\"))",
            ],
            _ => ["Value(Str(\"two 1.5\"))", "Value(Str(\"two 209 a=2 b=1\"))"],
        };
        assert_eq!(&got[..2], &want);
        assert_eq!(got[2], got[0], "no text of the last three is a name");
    }
}

const TRAPS: &str = "record State { level: f64 }
pub builder Patch {
  title: String,
  curve: (f64) -> f64,
  fix: (f64) -> f64,
}
fn apply(p: Patch, x: f64) -> f64 { return p.fix(p.curve(x)) }
pub language Patch {
  fn init(p: Patch) -> State { return State(level: 1.0) }
  fn step(st: inout State, p: Patch, nudge: [f64 max 4]) {
    for n in nudge {
      st.level = apply(p, st.level + n)
    }
  }
  fn text(st: State, p: Patch) -> String { return \"{p.name} {st.level}\" }
}
";

/// A trap inside a Program's lambda or a function it names: kind, span, function and counts agree
/// (`Rig::try_run` compares them).
#[test]
fn traps_inside_a_programs_function_fields_match_the_tree() {
    let progs = "use \"m.bench\" { Patch }
let table: [f64] = [1.0, 2.0, 4.0]
pub let a = Patch().title(\"a\").curve((x) => table[int(x)]).fix((y) => y * 2.0)
pub let b = Patch().title(\"b\").curve((x) => x + 1.0).fix(shout)
fn shout(y: f64) -> f64 { return y / 0.0 + f64(int(y) / int(y - 3.0)) }
";
    for name in ["a", "b"] {
        let mut rig = Rig::source(progs, &[("m.bench", TRAPS)]);
        rig.name = name.to_string();
        let p = rig.p();
        let st = match rig.run("init", vec![p.clone()]).outcome {
            Outcome::Value(v) => v,
            _ => panic!(),
        };
        let mut traps = 0;
        for n in [
            vec![0.0],
            vec![1.0, 2.0],
            vec![2.0],
            vec![5.0],
            vec![1.0, 0.0, 1.0, 0.0],
        ] {
            let ev = Val::List(Rc::new(n.iter().map(|x| Val::F64(*x)).collect()));
            if rig.try_run("step", vec![st.clone(), p.clone(), ev]).is_err() {
                traps += 1;
            }
        }
        assert!(traps >= 2, "{name} trapped {traps} times");
    }
}

/// A function of the entry file with a hook's name: `lower_program(.., &["text"])` must lower the hook.
#[test]
fn a_function_of_the_entry_file_does_not_shadow_a_hook_of_its_name() {
    let src = "record State { level: f64 }
pub builder Patch { title: String }
fn text(n: int) -> String { return \"fn {n}\" }
pub language Patch {
  fn init(p: Patch) -> State { return State(level: 1.0) }
  fn step(st: inout State, p: Patch, nudge: [f64 max 4]) { st.level += 1.0 }
  fn text(st: State, p: Patch) -> String { return \"hook {p.name} {st.level}\" }
}
pub let one = Patch().title(\"a\")
";
    let ck = check("main.bench", &format!("bench 1\n{src}\n"), &MemorySources::new());
    assert!(ck.ok());
    let p = bench_ir::lower_program(&ck, "one", &["text"]).expect("lowers");
    let params = p.funcs[p.entries[0].1.index()].params.len();
    assert_eq!(params, 2, "the hook `text(st, p)`, not the file's `fn text(n)`");
}

/// A named function passed for a function field is that Program's, as a lambda is.
#[test]
fn a_named_function_held_in_a_function_field_is_called() {
    let progs = "use \"m.bench\" { Patch }
fn twice(x: f64) -> f64 { return x * 2.0 }
pub let b = Patch().title(\"b\").soft((x) => x).curve(twice)
";
    let mut rig = Rig::source(progs, &[("m.bench", MOD)]);
    rig.name = "b".to_string();
    assert_eq!(texts(&mut rig, &[vec![1.0]])[0], "Value(Str(\"b 4\"))", "(1 + 1) * 2");
}
