//! rev50-bt: probes of build time (commit e58ba696). Each asserts what MODULES.md says.

use crate::build_common;

use build_common::outcome;

const MIXER: &str = "name Bus
name Ch
pub builder Strip { level: f64 = 1.0, mute: bool = false, ch: [new Ch] }
pub builder Mix {
  title: String,
  bus: [Bus: Strip],
  main: Strip?,
}
pub fn retitle(p: inout Mix) { p.title = \"x\" }
pub language Mix {}
";

const MIX_FILES: &[(&str, &str)] = &[("mix.bench", MIXER)];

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

/// Two Programs each declare `price` and `cost` with their own types: `[name.once]` is per
/// Program, so the types learned for one must not govern the other.
#[test]
fn name_types_are_per_program() {
    let r = outcome(
        "use \"cols.bench\" { Table, move }
pub let t1 = Table().make([price: (r) => 2.5, cost: (r) => 1.0])
pub let t2 = Table().make([price: (r) => \"x\", cost: (r) => \"y\"])
fn main() -> String { return move(t1) }",
        &[("cols.bench", COLUMNS)],
    );
    assert_eq!(r, "2.5");
}

const TABLE: &str = "name Col
union Step { make(c: new Col, f: (Row) -> f64), keep((Row) -> bool) }
union Problem { bad(at: Site), got(t: String, at: Site) }
record Row { cells: [Col: f64] }
pub builder Table { step: [Step], cap: int?, strip: Inner? }
pub builder Inner { x: f64, sub: [Inner2] }
pub builder Inner2 { y: f64 }
fn colsRead(s: Step) -> [Col] {
  return match s {
    .make(f) => reads(f, Col)
    .keep(test) => reads(test, Col)
  }
}
pub language Table {
  fn check(p: Table) -> [Problem] {
    var found: [Problem] = []
    for s in p.step { found.push(.got(t: colsRead(s).map((c) => String(c)).join(\"+\"), at: site(p))) }
    if p.strip != none { if p.strip.sub.count > 1 { found.push(.bad(at: site(p.strip.sub[1].y))) } }
    if p.strip != none { if p.strip.sub.count > 2 { found.push(.bad(at: site(p.strip.sub[9]))) } }
    return found
  }
  fn describe(e: Problem) -> Report {
    return match e {
      .bad(at) => Report(message: \"bad\", at: at)
      .got(t, at) => Report(level: .warning, message: \"reads {t}\", at: at)
    }
  }
}
";

/// `[settle.reads-results]`: names in the order written, so an argument written later is listed later.
#[test]
fn reads_order_is_written_order() {
    let r = outcome(
        "use \"table.bench\" { Table }
pub let t = Table()
  .make(a, f: (r) => 1.0)
  .make(b, f: (r) => 1.0)
  .make(c, f: (r) => r.cells[b, default: r.cells[a, default: 0.0]])",
        &[("table.bench", TABLE)],
    );
    assert!(r.contains("reads b+a"), "{r}");
}

/// `[settle.site-paths]`: a site through nested builders reaches the nested step's own text.
#[test]
fn site_through_nested_builders() {
    let r = outcome(
        "use \"table.bench\" { Table, Inner, Inner2 }
pub let t = Table()
  .strip(Inner().x(1.0)
    .sub(Inner2().y(1.0))
    .sub(Inner2().y(2.0)))",
        &[("table.bench", TABLE)],
    );
    assert_eq!(r, "problems: bad@main.bench:5 bad");
}

/// `[settle.site-paths]`: an index the Program does not have makes the site the field's, here the
/// `.strip(...)` step that owns the list, not the first item's.
#[test]
fn site_out_of_range_index_is_the_fields() {
    let r = outcome(
        "use \"table.bench\" { Table, Inner, Inner2 }
pub let t = Table()
  .strip(Inner().x(1.0)
    .sub(Inner2().y(1.0))
    .sub(Inner2().y(2.0))
    .sub(Inner2().y(3.0)))",
        &[("table.bench", TABLE)],
    );
    assert_eq!(r, "problems: bad@main.bench:5 bad; bad@main.bench:3 bad");
}

const NOTES: &str = "record Note { text: String, gain: f64 = 1.0 }
union Problem { at(s: Site) }
pub builder Page { note: [Note] }
pub language Page {
  fn check(p: Page) -> [Problem] {
    return [.at(s: site(p.note[0].gain)), .at(s: site(p.note[1].text)), .at(s: site(p.note[1].gain))]
  }
  fn describe(e: Problem) -> Report {
    return match e { .at(s) => Report(message: \"here\", at: s) }
  }
}
";

/// `[settle.site-paths]`: a record item's field is its own argument's text when the call wrote it,
/// and the item's call when it was defaulted.
#[test]
fn site_of_a_record_items_field() {
    let r = outcome(
        "use \"notes.bench\" { Page }
pub let t = Page()
  .note(
    text: \"a\",
    gain: 2.0)
  .note(
    text: \"b\")",
        &[("notes.bench", NOTES)],
    );
    assert_eq!(
        r,
        "problems: at@main.bench:5 here; at@main.bench:7 here; at@main.bench:6 here"
    );
}

/// `[builder.optional]`: an optional field called twice is refused.
#[test]
fn optional_twice_refused() {
    let r = outcome(
        "use \"table.bench\" { Table }
pub let t = Table().cap(1).cap(2)",
        &[("table.bench", TABLE)],
    );
    assert!(r.starts_with("refused:"), "{r}");
}

/// `[name.once]`: a map declares a name once.
#[test]
fn map_name_twice_refused() {
    let r = outcome(
        "use \"mix.bench\" { Mix, Strip }
pub let t = Mix().title(\"t\").bus(a, Strip()).bus(a, Strip())",
        MIX_FILES,
    );
    assert!(r.starts_with("refused:"), "{r}");
}

/// `[time.frozen]`: a hook may not change the builder value.
#[test]
fn frozen_through_inout() {
    let r = outcome(
        "use \"mix.bench\" { Mix, Strip, retitle }
pub let t = Mix().title(\"t\")
fn main() -> String {
  retitle(t)
  return t.title
}",
        MIX_FILES,
    );
    assert!(r.starts_with("refused:") || r == "t", "{r}");
}

/// `[time.frozen]`: a copy of a builder value changes without touching the original.
#[test]
fn frozen_copy() {
    let r = outcome(
        "use \"mix.bench\" { Mix }
pub let t = Mix().title(\"t\")
fn main() -> String {
  var q = t
  q.title = \"x\"
  return \"{t.title}{q.title}\"
}",
        MIX_FILES,
    );
    assert!(r.starts_with("refused:") || r == "tx", "{r}");
}

const PEEK: &str = "pub builder Mix { title: String, gain: f64 = 0.5 }
pub fn peekTitle(p: Mix) -> Mix { return p.with(gain: f64(p.title.chars.count)) }

pub language Mix {}
";

/// `[decide.partial-builder]`: a step function may not read a required field, which may not have
/// been called yet. The checker refuses a direct read (A074).
#[test]
fn step_function_reading_required_field() {
    let r = outcome(
        "use \"m.bench\" { Mix, peekTitle }
pub let a = Mix().peekTitle().title(\"t\")
fn main() -> String { return \"{a.gain}\" }",
        &[("m.bench", PEEK)],
    );
    assert_eq!(r, "refused:A074");
}

/// The checker sees only the step function's own reads: one a helper makes reaches the evaluator,
/// which traps `unset` where the field is read, not an internal error.
#[test]
fn step_function_reading_required_field_through_a_helper() {
    let r = outcome(
        "use \"m.bench\" { Mix, viaHelper }
pub let a = Mix().viaHelper().title(\"t\")
fn main() -> String { return \"{a.gain}\" }",
        &[("m.bench", HELPER)],
    );
    assert_eq!(r, "trap:unset@m.bench:2");
}

const HELPER: &str = "pub builder Mix { title: String, gain: f64 = 0.5 }
fn len(p: Mix) -> f64 { return f64(p.title.chars.count) }
pub fn viaHelper(p: Mix) -> Mix { return p.with(gain: len(p)) }
pub language Mix {}
";

const NAMED: &str = "pub builder Mix { title: String, gain: f64 = 0.5 }
pub language Mix {}
";

/// `[value.name]`: a chain a function builds at run time belongs to no Program's `let`, so its
/// name is empty, not the last top-level `let`'s.
#[test]
fn run_time_chain_has_no_program_name() {
    let r = outcome(
        "use \"m.bench\" { Mix }
pub let last = Mix().title(\"t\")
fn main() -> String {
  let q = Mix().title(\"u\")
  return \"[{q.name}][{last.name}]\"
}",
        &[("m.bench", NAMED)],
    );
    assert_eq!(r, "[][last]");
}
