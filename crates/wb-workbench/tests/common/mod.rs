//! Shared helpers and the test packages. Each package is a language with a port surface made for one
//! family of rules; none is a founding example's.

#![allow(dead_code)]

use bench_check::{MemorySources, check};
use bench_eval::{Budget, Program};
use wb_workbench::{Composition, compose};

/// Every port shape the wire rules need, no required input (so a file wires only what a test is
/// about). `pace` picks the clock: 0 demand, 1 a tick of 0.1 s, 2 a frame, 3 a tick of 0 (refused),
/// 4 a trap.
pub const HUB: &str = r#"bench 1

record Rec { n: int, w: f64 }
record Wide { n: int, w: f64, extra: bool }
record Plain { n: int }
record Named { id: int, w: f64 }
enum Mode { a, b }
enum Other { a, c }

export builder Hub {
  pace: int = 0,
}

record State {
  out level: f64,
  out count: int,
  out mode: Mode,
  out xs: [int max 3],
  out unit: f64 in 0...1,
  out rec: Rec,
  ticks: int = 0,
}

pub language Hub {
  fn clock(p: Hub) -> Clock {
    if p.pace == 1 {
      return .tick(seconds: 0.1)
    }
    if p.pace == 2 {
      return .frame
    }
    if p.pace == 3 {
      return .tick(seconds: 0.0)
    }
    if p.pace == 4 {
      return .tick(seconds: f64(1 / (p.pace - 4)))
    }
    return .demand
  }

  fn init(p: Hub) -> State {
    return State(level: 0.0, count: 0, mode: .a, xs: [], unit: 0.0, rec: Rec(n: 0, w: 0.0))
  }

  fn step(st: inout State, p: Hub, a: [Rec max 8], small: [Rec max 2], keep: [Rec last 1], wide: [Wide max 8], plain: [Plain max 8], named: [Named max 8], opt: f64 = 1.0, nmode: Mode = .a, other: Other = .a, xs3: [int max 4] = [], xs4: [int max 3] = [], ranged: f64 in 0...2 = 0.0, cnt: int = 0, sent: inout [Rec max 8], few: inout [Rec max 1], lots: inout [Wide max 8], plains: inout [Plain max 8]) {
    st.ticks += 1
  }

  fn text(st: State, p: Hub) -> String {
    return "hub {st.ticks}"
  }
}
"#;

/// Required inputs: a value input with no default, and a value input and an event input per declared
/// lane (`[port.each]`).
pub const STRICT: &str = r#"bench 1

record Job { id: int }

export name Lane

export builder Strict {
  lane: [new Lane],
}

record State {
  out total: f64,
  ticks: int = 0,
}

pub language Strict {
  fn clock(p: Strict) -> Clock {
    return .demand
  }

  fn init(p: Strict) -> State {
    return State(total: 0.0)
  }

  fn step(st: inout State, p: Strict, need: f64, level: [Lane: f64], jobs: [Lane: [Job max 4]]) {
    st.ticks += 1
  }
}
"#;

/// A part that reads a slider (`amount`) and makes one value output; `fast` makes it tick.
pub const KNOB: &str = r#"bench 1

export builder Knob {
  amount: Param<f64>,
  fast: bool = false,
}

record State {
  out reading: f64,
  out whole: int,
  ticks: int = 0,
}

pub language Knob {
  fn clock(p: Knob) -> Clock {
    if p.fast {
      return .tick(seconds: 0.1)
    }
    return .demand
  }

  fn init(p: Knob) -> State {
    return State(reading: p.amount.value, whole: 0)
  }

  fn step(st: inout State, p: Knob, gain: f64 = 1.0) {
    st.reading = p.amount.value * gain
  }

  fn text(st: State, p: Knob) -> String {
    return "knob {st.ticks}"
  }
}
"#;

/// Tagged ports: every shape the frame rules need. Two parts of it, `p` and `q`, have frames `a`, `b`
/// (1-D) and `sq`, `sr` (2-D) of their own, and share the units `mm` and `m`.
pub const PLATES: &str = r#"bench 1

use "units" { mm, m }

/// Millimeters along the bench, from its left end; x toward the right.
frame a: 1

/// Meters along the bench, from its left end; x toward the right.
frame b: 1

/// Cells of the square plate, from its top left corner; x right, y down.
frame sq: 2

/// Cells of the second plate, from its top left corner; x right, y down.
frame sr: 2

record Reading { len: f64 @ mm, at: point1 @ a }
record Metric { len: f64 @ m, at: point1 @ b }
record Bare { len: f64, at: f64 }
record Len { len: f64 @ mm }
record LenM { len: f64 @ m }
record Grid { size: f64 @ sq, spot: point2 @ sq, push: vec2 @ sq }
record GridR { size: f64 @ sr, spot: point2 @ sr, push: vec2 @ sr }
record Skew { size: f64 @ sr, spot: point2 @ sr, push: point2 @ sr }

export builder Plates {
  note: String = "",
}

record State {
  out reading: Reading,
  out bare: Bare,
  out lens: Len,
  out grid: Grid,
  out gridr: GridR,
  ticks: int = 0,
}

pub language Plates {
  fn clock(p: Plates) -> Clock {
    return .demand
  }

  fn init(p: Plates) -> State {
    return State(
      reading: Reading(len: 0.0, at: 0.0),
      bare: Bare(len: 0.0, at: 0.0),
      lens: Len(len: 0.0),
      grid: Grid(size: 0.0, spot: vec2(0.0, 0.0), push: vec2(0.0, 0.0)),
      gridr: GridR(size: 0.0, spot: vec2(0.0, 0.0), push: vec2(0.0, 0.0)),
    )
  }

  fn step(st: inout State, p: Plates, want_metric: Metric = Metric(len: 0.0, at: 0.0), want_reading: Reading = Reading(len: 0.0, at: 0.0), want_bare: Bare = Bare(len: 0.0, at: 0.0), want_lenm: LenM = LenM(len: 0.0), want_gridr: GridR = GridR(size: 0.0, spot: vec2(0.0, 0.0), push: vec2(0.0, 0.0)), want_skew: Skew = Skew(size: 0.0, spot: vec2(0.0, 0.0), push: vec2(0.0, 0.0)), heard: [Metric max 2], ping: inout [Reading max 2]) {
    st.ticks += 1
  }

  fn text(st: State, p: Plates) -> String {
    return "plates {st.ticks}"
  }
}
"#;

pub fn packages() -> MemorySources {
    MemorySources::new()
        .with_package("plates", PLATES)
        .with_package("hub", HUB)
        .with_package("strict", STRICT)
        .with_package("knob", KNOB)
}

/// A workbench file `w` with the given part lets (`lets`, after the `use` lines) and steps.
pub fn file(lets: &str, parts: &[&str], steps: &str) -> Composition {
    let parts: String = parts.iter().map(|p| format!("  .part({p})\n")).collect();
    let text = format!(
        "bench 1\nuse \"workbench\" {{ Workbench }}\nuse \"hub\" {{ Hub }}\nuse \"strict\" {{ Strict }}\nuse \"knob\" {{ Knob }}\nuse \"plates\" {{ Plates }}\n\
         {lets}\npub let w = Workbench()\n{parts}{steps}\n{show}",
        show = if steps.contains(".show(") {
            String::new()
        } else {
            format!("  .show({})\n", parts_first(&parts))
        }
    );
    compose_in(&packages(), &text, "w")
}

fn parts_first(parts: &str) -> String {
    parts
        .trim_start()
        .strip_prefix(".part(")
        .and_then(|r| r.split(')').next())
        .unwrap_or("p")
        .to_string()
}

/// Checks `entry` over the test packages, builds it and composes the workbench `name`.
pub fn compose_in(sources: &MemorySources, entry: &str, name: &str) -> Composition {
    let c = check("main.bench", entry, sources);
    assert!(
        c.ok(),
        "the test file does not check: {:?}\n{}",
        c.diagnostics
            .iter()
            .map(|d| format!("{} {}", d.diagnostic.code, d.diagnostic.message))
            .collect::<Vec<_>>(),
        entry
    );
    let mut built = Program::build(&c, Budget::default()).unwrap_or_else(|e| panic!("{e:?}"));
    compose(&c, &mut built.program, name)
}

/// A workbench file `w` over two `Hub` parts, `p` and `q`, with `steps` after the parts.
pub fn hub(steps: &str) -> Composition {
    hub_paced("", "", steps)
}

/// `hub`, with `p_extra` and `q_extra` chained on each part (`.pace(1)`).
pub fn hub_paced(p_extra: &str, q_extra: &str, steps: &str) -> Composition {
    hub_text(p_extra, q_extra, steps).1
}

/// `hub_paced`, with the file's text, so a test can read what a finding's range covers.
pub fn hub_text(p_extra: &str, q_extra: &str, steps: &str) -> (String, Composition) {
    let text = format!(
        "bench 1\nuse \"workbench\" {{ Workbench }}\nuse \"hub\" {{ Hub }}\n\
         let p = Hub(){p_extra}\nlet q = Hub(){q_extra}\n\
         pub let w = Workbench()\n  .part(p)\n  .part(q)\n{steps}\n  .show(p)\n"
    );
    let c = compose_in(&packages(), &text, "w");
    (text, c)
}

/// The text a finding's range covers.
pub fn at<'a>(text: &'a str, c: &Composition, i: usize) -> &'a str {
    let r = c.diagnostics[i].diagnostic.range;
    &text[r.start..r.end]
}

pub fn describe(c: &Composition) -> String {
    c.diagnostics
        .iter()
        .map(|d| format!("{} {} | {}", d.diagnostic.code, d.diagnostic.message, d.diagnostic.tip))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The codes of every diagnostic, in order.
pub fn codes(c: &Composition) -> Vec<String> {
    c.diagnostics.iter().map(|d| d.diagnostic.code.clone()).collect()
}

/// The composition has no finding of any severity.
#[track_caller]
pub fn clean(c: &Composition) {
    assert!(c.diagnostics.is_empty(), "expected no finding, got:\n{}", describe(c));
}

/// The composition has a finding `code` whose message or tip mentions `needle`.
#[track_caller]
pub fn refused(c: &Composition, code: &str, needle: &str) {
    let hit = c.diagnostics.iter().any(|d| {
        d.diagnostic.code == code && (d.diagnostic.message.contains(needle) || d.diagnostic.tip.contains(needle))
    });
    assert!(hit, "expected {code} mentioning `{needle}`, got:\n{}", describe(c));
}

/// The composition has exactly one finding, `code`, whose message or tip mentions `needle`.
#[track_caller]
pub fn only(c: &Composition, code: &str, needle: &str) {
    assert_eq!(codes(c), [code], "expected only {code}, got:\n{}", describe(c));
    refused(c, code, needle);
}
