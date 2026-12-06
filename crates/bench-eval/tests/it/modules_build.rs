//! Build time (MODULES.md "Build time and run time", "The builder value", "Checks and problems"):
//! a Program's chain evaluates to a builder value, every top-level `let` once, then `check` and
//! `describe`; a trap, or a problem `check` reports at `.error`, stops the build at its place.
//! `ok!` and `bad!` are read by bench-check's `tests/coverage_modules.rs`, as its own files are.
//!
//! The harness's outcome: `refused:<codes>` when the checker refuses; `trap:<code>@<file>:<line>`
//! when the build traps; `problems:` and each `<code>@<file>:<line> <message>` when `check`
//! stops it; otherwise each warning, then `main`'s value when the entry file has `main`, else the
//! run: `init`, three `step`s and `text` of the first Program.

use crate::build_common;

use build_common::outcome;

macro_rules! ok {
    ($name:ident, $id:expr, $entry:expr, $files:expr, $want:expr) => {
        #[test]
        fn $name() {
            let _rule: &str = $id;
            assert_eq!(outcome($entry, $files), $want);
        }
    };
}
macro_rules! bad {
    ($name:ident, $id:expr, $entry:expr, $files:expr, $want:expr) => {
        #[test]
        fn $name() {
            let _rule: &str = $id;
            assert_eq!(outcome($entry, $files), $want);
        }
    };
}

/// An FM patch: operators declared by name with a ratio, a modulation list of cases in program
/// order, tags, a curve lambda, and a state that steps the curve.
const SYNTH: &str = "name Op
union Mod { route(from: Op, to: Op, depth: f64 = 0.5), mute(op: Op), solo(Op) }
union Problem { silent(at: Site), loud(ratio: f64, at: Site), feedback(at: Site) }
record State { level: f64, steps: int }
pub builder Patch {
  title: String,
  gain: f64 = 0.5,
  note: String?,
  op: [Op: f64],
  tag: [String],
  mod: [Mod],
  curve: (f64) -> f64,
}
pub language Patch {
  fn check(p: Patch) -> [Problem] {
    var found: [Problem] = []
    if p.op.count == 0 { found.push(.silent(at: site(p))) }
    for (o, r) in p.op {
      if r > 8.0 { found.push(.loud(ratio: r, at: site(p.op[o]))) }
    }
    for (i, m) in p.mod.indexed() {
      match m {
        .route(from, to) => { if from == to { found.push(.feedback(at: site(p.mod[i]))) } }
        _ => {}
      }
    }
    return found
  }
  fn describe(e: Problem) -> Report {
    return match e {
      .silent(at) => Report(message: \"no operators\", at: at)
      .loud(ratio, at) => Report(level: .warning, message: \"ratio {ratio} is loud\", at: at)
      .feedback(at) => Report(message: \"an operator modulates itself\", tip: \"route it to another\", at: at)
    }
  }
  fn init(p: Patch) -> State { return State(level: p.gain, steps: 0) }
  fn step(st: inout State, p: Patch) {
    st.level = p.curve(st.level)
    st.steps += 1
  }
  fn text(st: State, p: Patch) -> String { return \"{p.name} {p.title}: {st.level} after {st.steps}\" }
}
";

fn synth() -> &'static [(&'static str, &'static str)] {
    &[("synth.bench", SYNTH)]
}

// ---- the builder value: each form fills its field as [builder.*] says ----
ok!(
    value_fields_ok,
    "value.fields",
    "use \"synth.bench\" { Patch }
pub let bell = Patch()
  .title(\"bell\")
  .op(car, 1.0)
  .mute(car)
  .op(mod1, 3.5)
  .route(from: mod1, to: car)
  .solo(mod1)
  .tag(\"a\")
  .tag(\"b\")
  .curve((x) => x * 2.0)
fn main() -> String {
  let ops = bell.op.keys.map((k) => String(k)).join(\",\")
  let mods = bell.mod.map((m) => match m {
    .route(from, to, depth) => \"route {from} {to} {depth}\"
    .mute(op) => \"mute {op}\"
    .solo(o) => \"solo {o}\"
  }).join(\",\")
  return \"{bell.name} {bell.title} {bell.gain} {bell.note == none} {ops} {bell.op.values[1]} {bell.tag.join(\"+\")} {mods} {bell.curve(1.5)}\"
}",
    synth(),
    "bell bell 0.5 true car,mod1 3.5 a+b mute car,route mod1 car 0.5,solo mod1 3"
);
bad!(
    value_fields_bad,
    "value.fields",
    "use \"synth.bench\" { Patch }
pub let bell = Patch().title(\"bell\").op(car, 1.0)",
    synth(),
    "refused:A064"
);

// ---- [time.build] every top-level let is computed once, when the workbench loads ----
ok!(
    time_build_ok,
    "time.build",
    "use \"synth.bench\" { Patch }
fn twice(x: f64) -> f64 { return x * 2.0 }
let base: f64 = twice(1.5)
let ratios: [f64] = [base, base + 1.0]
pub let bell = Patch().title(\"bell\").op(car, ratios[1]).curve((x) => x)
fn main() -> f64 { return bell.op.values[0] }",
    synth(),
    "4"
);
bad!(
    time_build_bad,
    "time.build",
    "use \"synth.bench\" { Patch }
let ratios: [f64] = []
let first: f64 = ratios[0]
pub let bell = Patch().title(\"bell\").op(car, first).curve((x) => x)",
    synth(),
    "trap:index@main.bench:3"
);

// ---- [time.run] init once, then step and text many times ----
ok!(
    time_run_ok,
    "time.run",
    "use \"synth.bench\" { Patch }
pub let bell = Patch().title(\"bell\").op(car, 1.0).curve((x) => x * 2.0)",
    synth(),
    "text:bell bell: 4 after 3"
);
bad!(
    time_run_bad,
    "time.run",
    "use \"synth.bench\" { Patch }
let empty: [f64] = []
pub let bell = Patch().title(\"bell\").op(car, 1.0).curve((x) => empty[0])",
    synth(),
    "built; run trap:index@main.bench:3"
);

// ---- [time.capture] a Program lambda copies in the file's lets, and reads params and names ----
ok!(
    time_capture_ok,
    "time.capture",
    "use \"synth.bench\" { Patch }
let k: f64 = 3.0
let drive = param(0.25, in: 0...1)
pub let bell = Patch().title(\"bell\").op(car, 1.0).tag(\"x\").curve((x) => x * k + drive.value)
fn main() -> f64 { return bell.curve(1.0) }",
    synth(),
    "3.25"
);
bad!(
    time_capture_bad,
    "time.capture",
    "use \"synth.bench\" { Patch }
pub let a = Patch().title(\"a\").op(car, 1.0).curve((x) => x)
pub let b = Patch().title(\"b\").op(mod1, 1.0).curve((x) => if car == car { x } else { 0.0 })",
    synth(),
    "refused:A001"
);

// ---- [settle.capture-more] a Program lambda also reads an enclosing lambda's names and imports ----
ok!(
    capture_more_ok,
    "settle.capture-more",
    "use \"synth.bench\" { Patch }
use \"consts.bench\" { scale }
pub let bell = Patch().title(\"bell\").op(car, 1.0).curve((x) => [1.0, 2.0].map((y) => y * x * scale).reduce(0.0, (a, b) => a + b))
fn main() -> f64 { return bell.curve(2.0) }",
    &[("synth.bench", SYNTH), ("consts.bench", "pub let scale: f64 = 10.0\n")],
    "60"
);
bad!(
    capture_more_bad,
    "settle.capture-more",
    "use \"synth.bench\" { Patch }
use \"consts.bench\" { scale }
pub let bell = Patch().title(\"bell\").op(car, 1.0).curve((x) => x * hidden)",
    &[
        ("synth.bench", SYNTH),
        ("consts.bench", "pub let scale: f64 = 10.0\nlet hidden: f64 = 2.0\n")
    ],
    "refused:A001"
);

// ---- [settle.build-errors] a trap in a let, or an error `check` reports, stops the build ----
ok!(
    build_errors_ok,
    "settle.build-errors",
    "use \"synth.bench\" { Patch }
pub let bell = Patch()
  .title(\"bell\")
  .op(car, 9.0)
  .curve((x) => x)
fn main() -> String { return bell.title }",
    synth(),
    "warning:loud@main.bench:4 ratio 9 is loud; bell"
);
bad!(
    build_errors_bad,
    "settle.build-errors",
    "use \"synth.bench\" { Patch }
pub let bell = Patch()
  .title(\"bell\")
  .op(car, 1.0)
  .op(mod1, 2.0)
  .route(from: mod1, to: mod1)
  .curve((x) => x)",
    synth(),
    "problems: feedback@main.bench:6 an operator modulates itself"
);
bad!(
    build_errors_no_operators,
    "settle.build-errors",
    "use \"synth.bench\" { Patch }
pub let quiet = Patch().title(\"quiet\").curve((x) => x)",
    synth(),
    "problems: silent@main.bench:2 no operators"
);

/// A pipeline of columns: each step makes one column from the ones before it; `check` refuses a
/// step that reads a column no earlier step made (`[check.reads]`).
const TABLE: &str = "name Col
union Step { make(c: new Col, f: (Row) -> f64), keep((Row) -> bool) }
union Problem { early(col: Col, at: Site) }
record Row { cells: [Col: f64] }
pub builder Table { step: [Step] }
fn colsRead(s: Step) -> [Col] {
  return match s {
    .make(f) => reads(f, Col)
    .keep(test) => reads(test, Col)
  }
}
pub language Table {
  fn check(p: Table) -> [Problem] {
    var found: [Problem] = []
    var made: [Col] = []
    for (i, s) in p.step.indexed() {
      for c in colsRead(s) {
        if !made.contains(c) { found.push(.early(col: c, at: site(p.step[i]))) }
      }
      match s {
        .make(c) => made.push(c)
        _ => {}
      }
    }
    return found
  }
  fn describe(e: Problem) -> Report {
    return match e {
      .early(col, at) => Report(message: \"{col} is read before it is made\", at: at)
    }
  }
}
pub fn names(p: Table) -> String {
  return p.step.map((s) => colsRead(s).map((c) => String(c)).join(\"+\")).join(\",\")
}
";

// ---- [settle.reads-results] each name once, at its first read, nested lambdas included ----
ok!(
    reads_results_ok,
    "settle.reads-results",
    "use \"table.bench\" { Table, names }
pub let t = Table()
  .make(a, f: (r) => 1.0)
  .make(b, f: (r) => r.cells[a, default: 0.0] * 2.0)
  .make(c, f: (r) => [1.0].map((x) => r.cells[b, default: x] + r.cells[a, default: x] + r.cells[b, default: x]).reduce(0.0, (s, y) => s + y))
  .keep((r) => r.cells[c, default: 0.0] > 0.0)
fn main() -> String { return names(t) }",
    &[("table.bench", TABLE)],
    ",a,b+a,c"
);
bad!(
    reads_results_bad,
    "settle.reads-results",
    "use \"table.bench\" { Table }
pub let t = Table()
  .make(a, f: (r) => r.cells[b, default: 0.0])
  .make(b, f: (r) => 1.0)",
    &[("table.bench", TABLE)],
    "problems: early@main.bench:3 b is read before it is made"
);

/// A mixer: buses declared by name, each a nested chain of its own; a step function and one with
/// a `new` parameter; a send to an operator or a bus, written with the bare name.
const MIXER: &str = "name Bus
name Ch
union Target { toCh(c: Ch), toBus(b: Bus) }
pub builder Strip { level: f64 = 1.0, mute: bool = false, ch: [new Ch] }
pub builder Mix {
  title: String,
  gain: f64 = 0.5,
  bus: [Bus: Strip],
  main: Strip?,
  send: Target?,
}
pub fn louder(p: Mix, by: f64) -> Mix { return p.with(gain: p.gain * by) }
pub fn solo(p: Mix, b: new Bus, level: f64) -> Mix {
  var buses = p.bus
  buses[b] = Strip().level(level)
  return p.with(bus: buses)
}
pub fn describe(m: Mix) -> String {
  var parts: [String] = []
  for (b, s) in m.bus { parts.push(\"{b}:{s.level}:{s.mute}:{s.ch.count}:{s.name}\") }
  if m.send != none {
    match m.send {
      .toCh(c) => parts.push(\"ch {c}\")
      .toBus(b) => parts.push(\"bus {b}\")
    }
  }
  if m.main != none { parts.push(\"main {m.main.level}\") }
  return \"{m.name} {m.title} {m.gain} {parts.join(\" \")}\"
}
pub language Mix {}
";

ok!(
    nested_chains_and_step_functions,
    "builder.nested",
    "use \"mix.bench\" { Mix, Strip, louder, solo, describe }
pub let night = Mix()
  .title(\"night\")
  .bus(drums, Strip().level(0.8).ch(kick).ch(snare))
  .louder(3.0)
  .solo(keys, 0.25)
  .main(Strip().mute(true))
  .send(drums)
fn main() -> String { return describe(night) }",
    &[("mix.bench", MIXER)],
    "night night 1.5 drums:0.8:false:2:night keys:0.25:false:0:night bus drums main 1"
);
ok!(
    nested_value_name_is_the_programs,
    "settle.value-name",
    "use \"mix.bench\" { Mix, Strip }
pub let day = Mix().title(\"day\").main(Strip().level(0.5))
fn main() -> String { return day.main?.name ?? \"\" }",
    &[("mix.bench", MIXER)],
    "day"
);

/// Columns that carry a type: a step makes one, and `move` copies the first column's value under
/// the second's name, which traps when their types differ (`[decide.value-write]`).
const COLUMNS: &str = "name Col<T in f64, String>
type Row = [Col<T>: T]
union Step { make([Col<T>: (Row) -> T]) }
pub builder Table { step: [Step] }
pub fn move(p: Table) -> String {
  var row: Row = []
  var names: [Col] = []
  for s in p.step {
    match s {
      .make(made) => {
        for (c, f) in made {
          row[c] = f(row)
          names.push(c)
        }
      }
    }
  }
  let a = names[0]
  let b = names[1]
  if row[a] != none { row[b] = row[a] }
  if row[b] != none { return \"{row[b]}\" }
  return \"\"
}
pub language Table {}
";

// ---- [decide.value-write] a Value written under a name of another type traps `name-type` ----
ok!(
    value_write_same_type,
    "decide.value-write",
    "use \"cols.bench\" { Table, move }
pub let t = Table().make([price: (r) => 2.5, cost: (r) => 1.0])
fn main() -> String { return move(t) }",
    &[("cols.bench", COLUMNS)],
    "2.5"
);
bad!(
    value_write_other_type,
    "decide.value-write",
    "use \"cols.bench\" { Table, move }
pub let t = Table().make([price: (r) => 2.5]).make([label: (r) => \"x\"])
fn main() -> String { return move(t) }",
    &[("cols.bench", COLUMNS)],
    "trap:name-type@cols.bench:20"
);

/// MODULES.md's worked example (typed names, declared and read back) with real names: `apply`
/// runs the steps over a bag, `shown` prints every entry in the order the Program declared it.
const TYPED_STEPS: &str = "name Key<T in f64, String, bool> shared
type Bag = [Key<T>: T]
union Step {
  one(k: new Key<T>, make: (Bag) -> T),
  many(made: [Key<T>: (Bag) -> T]),
  keep((Bag) -> bool),
}
pub builder B { step: [Step] }
fn apply(p: B, bag: Bag) -> Bag? {
  var out = bag
  for s in p.step {
    match s {
      .one(k, make) => out[k] = make(out)
      .many(made) => {
        for (k, f) in made { out[k] = f(out) }
      }
      .keep(test) => { if !test(out) { return none } }
    }
  }
  return out
}
fn namesMade(s: Step) -> [Key] {
  return match s {
    .one(k) => [k]
    .many(made) => made.keys
    .keep => []
  }
}
pub fn shown(p: B) -> String {
  let bag: Bag = []
  let got = apply(p, bag)
  if got == none { return \"kept none\" }
  var parts: [String] = []
  for s in p.step {
    for k in namesMade(s) {
      if got[k] != none { parts.push(\"{k}={got[k]}\") }
    }
  }
  return parts.join(\" \")
}
pub language B {}
";

// ---- [case.type-var] a case's name takes the type of its lambda's result; the value is built ----
ok!(
    case_type_var_builds,
    "case.type-var",
    "use \"steps.bench\" { B, shown }
pub let p = B()
  .one(a, make: (b) => 1.5 + 2.0)
  .one(c, make: (b) => \"hi\")
  .many([d: (b) => true, e: (b) => 4.5])
  .keep((b) => b[a] != none)
fn main() -> String { return shown(p) }",
    &[("steps.bench", TYPED_STEPS)],
    "a=3.5 c=hi d=true e=4.5"
);
ok!(
    case_type_var_keep_fails,
    "case.type-var",
    "use \"steps.bench\" { B, shown }
pub let p = B().one(a, make: (b) => 1.5 + 2.0).keep((b) => false)
fn main() -> String { return shown(p) }",
    &[("steps.bench", TYPED_STEPS)],
    "kept none"
);
bad!(
    case_type_var_unlisted_result,
    "case.type-var",
    "use \"steps.bench\" { B, shown }
pub let p = B().one(a, make: (b) => int(1))
fn main() -> String { return shown(p) }",
    &[("steps.bench", TYPED_STEPS)],
    "refused:A009"
);

/// Two builder fields declare `Frame`, so a read `p.source[f]` is optional (`[decide.plain-read]`).
const FRAMES: &str = "name Frame
union Problem { odd(n: int, at: Site) }
pub builder Src { numbers: [int] }
pub builder B { source: [Frame: Src], table: [Frame: Src] }
fn odds(p: B, f: Frame) -> [Problem] {
  var found: [Problem] = []
  for i in 0 ..< 3 {
    if i != 1 { found.push(.odd(n: i, at: site(p.source[f].numbers[i]))) }
  }
  return found
}
pub language B {
  fn check(p: B) -> [Problem] { return p.source.keys.flatMap((f) => odds(p, f)) }
  fn describe(e: Problem) -> Report {
    return match e { .odd(n, at) => Report(message: \"index {n}\", at: at) }
  }
}
";

// [settle.site-paths] (session 52): a path may pass through an optional read; a present index gives
// its own site, one the Program lacks (index 2 of two numbers) gives the owner's.
bad!(
    site_path_through_optional_read,
    "settle.site-paths",
    "use \"frames.bench\" { B, Src }
pub let p = B()
  .source(a, Src()
    .numbers(5)
    .numbers(6))",
    &[("frames.bench", FRAMES)],
    "problems: odd@main.bench:4 index 0; odd@main.bench:3 index 2"
);
