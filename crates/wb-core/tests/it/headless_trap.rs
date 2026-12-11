//! A trap that stops a run is reported where it happens (job IYD9KJ): the page's Diagnostics list holds it, and the
//! headless command that ran into it fails with its code.

use super::headless_page::program;
use wb_abi::{Request, RunFile, RunJob, RunSlots, schema::job_kind};
use wb_core::headless::{Batch, Page, Status, batch_text};
use wb_core::session_run::{SessionRun, Taken};
use wb_core::texts::{Doc, Open, PackageDoc};

/// Steps at 0 s, 1 s and 2 s; the third step traps.
const TICK: &str = r#"bench 1
use view { Node, View, el, text }

record State { n: int }
pub builder Counter { step: int in 1...5 = 1 }
pub language Counter {
  fn clock(p: Counter) -> Clock { return .tick(seconds: 1) }
  fn init(p: Counter) -> State { return State(n: 0) }
  fn step(st: inout State, p: Counter) {
    st.n += p.step
    if st.n >= 3 { st.n += int(1.5) }
  }
}
pub let counter = Counter()

pub ui Counter {
  fn board(st: State, p: Counter, v: View) -> Node { return el(.div, .(), [text("n {st.n}")]) }
}
"#;

/// No clock: only a person's input steps it, and a press traps.
const DEMAND: &str = r#"bench 1
use view { Node, View, el, text, send }

record Bump { by: int in 0...9 }
record State { n: int }
pub builder Counter { step: int in 1...5 = 1 }
pub language Counter {
  fn clock(p: Counter) -> Clock { return .demand }
  fn init(p: Counter) -> State { return State(n: 0) }
  fn step(st: inout State, p: Counter, bump: [Bump last 1]) {
    for b in bump { st.n += int(1.5) + b.by }
  }
}
pub let counter = Counter()

pub ui Counter {
  control bump = .record
  fn board(st: State, p: Counter, v: View) -> Node {
    return el(.div, .(), [el(.button, .(key: "bump", on: send(bump, Bump(by: 1))), [text("Bump")])])
  }
}
"#;

/// A workbench file whose one part is `TICK`'s Program, from a package.
const BENCH: &str = "bench 1\nuse workbench { Workbench }\nuse counter { Counter }\nlet c = Counter()\n\
pub let w = Workbench().part(c).show(c)\n";

/// `TICK` as its package's file.
fn packaged() -> String {
    TICK.replace("pub builder", "export builder")
        .replace("pub let counter = Counter()\n", "")
}

fn bench() -> Open {
    Open {
        book: Vec::new(),
        program: Some(("main.bench".into(), BENCH.into())),
        packages: vec![PackageDoc {
            label: "counter".into(),
            files: vec![Doc {
                path: "counter.bench".into(),
                bytes: packaged().into_bytes(),
            }],
        }],
    }
}

const SAID: &str = "`step` trapped: conversion";

/// The `line:column` (both 1-based) of `marker`'s first occurrence in `text`: how a run's trap
/// row names the source line it is at (leaf q93trap).
fn place_of(text: &str, marker: &str) -> String {
    let start = text.find(marker).expect("the marker");
    let line = 1 + text[..start].matches('\n').count();
    let col = start - text[..start].rfind('\n').map_or(0, |i| i + 1);
    format!("{}:{}", line, col + 1)
}

fn error(b: &Batch, i: usize) -> (&str, &str) {
    match &b.blocks[i].status {
        Status::Error { code, message, .. } => (code, message),
        s => panic!("block {i} is {s:?}:\n{}", batch_text(b)),
    }
}

fn ok(b: &Batch, i: usize) {
    assert!(
        matches!(b.blocks[i].status, Status::Ok),
        "block {i}:\n{}",
        batch_text(b)
    );
}

#[test]
fn the_wait_that_runs_into_a_trap_fails_and_diagnostics_lists_it() {
    let mut page = Page::open(program(TICK));
    let b = page.run_script("wait for=1\nwait for=3\ndiagnostics\nwait for=1\nexpect state=n value=2\n");
    ok(&b, 0);
    let (code, message) = error(&b, 1);
    assert_eq!(code, "N015", "{}", batch_text(&b));
    assert!(message.contains(SAID) && message.contains("at 2/1"), "{message}");
    // `diagnostics` runs after the stop: it is where the stop is read
    let (code, _) = error(&b, 2);
    assert_eq!(code, "WB021", "{}", batch_text(&b));
    let text = batch_text(&b);
    // the row names the hook, the instant and the source line the trap is at
    assert!(
        text.contains("diag main.bench N015 error: at 2/1: `step` trapped: conversion"),
        "{text}"
    );
    let want = format!("main.bench:{}", place_of(TICK, "int(1.5)"));
    assert!(
        text.contains(&want) && text.contains(&format!("at {want}")),
        "the row names no source line:\n{text}"
    );
    // later acts and assertions cascade, as after any failed act
    assert!(matches!(b.blocks[3].status, Status::Cascaded { line: 2 }), "{text}");
    assert!(matches!(b.blocks[4].status, Status::Cascaded { line: 2 }), "{text}");
}

#[test]
fn a_stop_is_said_once_by_a_command_and_stays_listed() {
    let mut page = Page::open(program(TICK));
    assert!(page.run_script("wait for=3\n").failed());
    let b = page.run_script("wait for=1\ndiagnostics\n");
    ok(&b, 0);
    assert_eq!(error(&b, 1).0, "WB021", "{}", batch_text(&b));
}

#[test]
fn an_edit_that_restarts_the_run_takes_the_stop_off_the_list() {
    let mut page = Page::open(program(TICK));
    assert!(page.run_script("wait for=3\n").failed());
    page.edit_text(0, &TICK.replace("int(1.5)", "1"));
    let b = page.run_script("wait for=1\ndiagnostics\n");
    assert!(!b.failed(), "{}", batch_text(&b));
}

#[test]
fn a_persons_input_that_traps_a_demand_run_fails_its_command() {
    for act in ["press label=Bump", "control name=bump by=1"] {
        let mut page = Page::open(program(DEMAND));
        let b = page.run_script(&format!("{act}\ndiagnostics\n"));
        let (code, message) = error(&b, 0);
        assert_eq!(code, "N015", "{act}:\n{}", batch_text(&b));
        assert!(message.contains(SAID), "{message}");
        assert_eq!(error(&b, 1).0, "WB021", "{act}:\n{}", batch_text(&b));
    }
}

#[test]
fn a_part_that_traps_is_named() {
    let mut page = Page::open(bench());
    let b = page.run_script("wait for=1\nwait for=3\ndiagnostics\n");
    ok(&b, 0);
    let (code, message) = error(&b, 1);
    assert_eq!(code, "N015", "{}", batch_text(&b));
    assert!(
        message.contains("part `c` at 2/1: `step` trapped: conversion"),
        "{message}"
    );
    assert_eq!(error(&b, 2).0, "WB021", "{}", batch_text(&b));
}

/// The page, which has no commands: the display frame that runs into the trap sends the editor core the `halted` slot.
#[test]
fn the_frame_that_traps_sends_the_halted_slot() {
    let part = RunFile {
        pkg: 1,
        path: "counter/counter.bench".into(),
        bytes: packaged().into_bytes(),
    };
    // q93trap: a single Program's trap names its line in `main.bench`; a part's names its line in
    // its own package file, the way the run's file table calls it.
    let wants = [
        format!("main.bench:{}", place_of(TICK, "int(1.5)")),
        format!("counter/counter.bench:{}", place_of(&packaged(), "int(1.5)")),
    ];
    for ((text, files), want) in [(TICK, Vec::new()), (BENCH, vec![part])].into_iter().zip(&wants) {
        let mut s = SessionRun::new();
        let job = RunJob {
            job: 1,
            name: "main.bench".into(),
            text: text.into(),
            files,
            step: 1,
            kind: job_kind::TEXT,
            ..RunJob::default()
        };
        assert_eq!(s.take(&job, None).taken, Taken::Opened);
        s.show_frame(0);
        let mut halted = Vec::new();
        for i in 0..200 {
            for r in s.display_frame(1000.0 + f64::from(i) * 1000.0 / 60.0).requests {
                if let Request::Slots { bytes } = r {
                    halted = RunSlots::decode(&bytes).expect("slots").halted;
                }
            }
        }
        assert_eq!(halted.len(), 1, "{halted:?}");
        assert_eq!(halted[0].code, "N015");
        assert!(halted[0].message.contains(SAID), "{}", halted[0].message);
        assert!(
            halted[0].message.contains(&format!("at {want}")),
            "the row names no source line: {}",
            halted[0].message
        );
    }
}
