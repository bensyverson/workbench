//! Every request gets one outcome, and `Started` arrives once (bench/HOST.md `[host.headless]`, `[host.started]`).
//! Every case runs the binary on temp folders.

use crate::run_fetch::{Dir, out, package};

const HEAD: &str = "bench 1\n\
use host { Endpoint, Fetch, Fetched, Save, Saved, Started, get }\n\
use view { Node, View, el, send, text }\n\
let api: Endpoint = Endpoint(origin: \"https://a.example\")\n";

/// A Program that asks once at the start; `again` runs for each answer.
fn asks_at_start(again: &str) -> String {
    format!(
        "{HEAD}record State {{ starts: int = 0 }}\n\
pub builder P {{ x: int = 0 }}\n\
pub language P {{\n\
  fn init(p: P) -> State {{ return State() }}\n\
  fn step(st: inout State, p: P, s: [Started max 1], asks: inout [Fetch max 8], got: [Fetched max 8]) {{\n\
    for x in s {{ asks.push(api.get(\"/\", \"\")) }}\n\
    for a in got {{ {again} }}\n\
  }}\n\
}}\n\
pub let prog = P()\n\
pub ui P {{\n  /// Board\n  fn board(st: State, p: P, v: View) -> Node {{ return el(.div, .(), [text(\"{{st.starts}}\")]) }}\n}}\n"
    )
}

const DONE: &str = r#"[{"request": "fetch", "outcome": "done", "status": 200}]"#;

#[test]
fn a_script_that_ends_answers_the_openings_fetches() {
    let d = Dir::new("end-unmatched");
    d.put("p.bench", &asks_at_start(""));
    d.put("none.json", "[]");
    d.put("rows.json", DONE);
    for script in ["", "names\n", "# nothing\n"] {
        let o = d.wb(&["run", "p.bench", "--responses", "none.json"], script);
        assert_eq!(o.status.code(), Some(1), "{script:?}\n{}", out(&o));
        assert!(out(&o).contains(".refused(request: Fetch("), "{}", out(&o));
        let o = d.ok(&["run", "p.bench", "--responses", "rows.json"], script);
        assert!(o.contains(".done(request: Fetch("), "{script:?}\n{o}");
    }
    // a `respond` with no command after it answers too
    let o = d.ok(&["run", "p.bench"], "respond to=asks outcome=done status=201\n");
    assert!(o.contains("status: 201"), "{o}");
    let o = d.ok(&["run", "p.bench", "--json"], "");
    assert!(o.contains(".done(") || o.contains(".refused("), "{o}");
}

#[test]
fn a_script_that_ends_on_a_program_that_never_settles_says_what_it_left() {
    let d = Dir::new("end-forever");
    d.put("p.bench", &asks_at_start("asks.push(api.get(\"/\", \"\"))"));
    let o = d.wb(&["run", "p.bench"], "");
    assert_eq!(o.status.code(), Some(1), "{}", out(&o));
    assert!(out(&o).contains("unanswered when the script ended"), "{}", out(&o));
}

#[test]
fn a_program_that_fetches_nothing_prints_nothing_more_when_its_script_ends() {
    let d = Dir::new("end-quiet");
    d.put(
        "p.bench",
        "bench 1\nuse view { Node, View, el, text }\nrecord State { n: int = 0 }\npub builder P { x: int = 0 }\n\
         pub language P {\n  fn init(p: P) -> State { return State() }\n  fn step(st: inout State, p: P) {}\n}\n\
         pub let prog = P()\npub ui P {\n  /// Board\n  fn board(st: State, p: P, v: View) -> Node { return el(.div, .(), [text(\"{st.n}\")]) }\n}\n",
    );
    let o = d.ok(&["run", "p.bench"], "");
    assert!(o.ends_with("0 ok, 0 failed, 0 cascaded\n"), "{o}");
    assert_eq!(o.matches("> ").count(), 1, "{o}");
}

#[test]
fn a_save_after_64_fetches_is_still_answered() {
    let src = format!(
        "{HEAD}record State {{ f: int = 0, s: int = 0 }}\n\
pub builder P {{ x: int = 0 }}\n\
pub language P {{\n\
  fn init(p: P) -> State {{ return State() }}\n\
  fn step(st: inout State, p: P, b: [Started max 1], asks: inout [Fetch max 200], got: [Fetched max 200], saves: inout [Save max 4], saved: [Saved max 4]) {{\n\
    for x in b {{\n      for i in 0 ..< 70 {{ asks.push(api.get(\"/{{i}}\", \"\")) }}\n    }}\n\
    for a in got {{\n      st.f += 1\n      if st.f == 1 {{ saves.push(Save(name: \"a.txt\", media: \"text/plain\", bytes: \"x\".utf8)) }}\n    }}\n\
    for a in saved {{ st.s += 1 }}\n\
  }}\n\
}}\n\
pub let prog = P()\n\
pub ui P {{\n  /// Board\n  fn board(st: State, p: P, v: View) -> Node {{ return el(.div, .(), [text(\"f={{st.f}} s={{st.s}}\")]) }}\n}}\n"
    );
    let d = Dir::new("save-after");
    d.put("p.bench", &src);
    let o = d.ok(&["run", "p.bench"], "wait for=1\nwait for=1\nprint pane=board\n");
    assert!(o.contains("f=70 s=1"), "{o}");
}

/// A Program counting its `Started`; `ui` is what its `ui` block declares besides the board.
fn counts(ui: &str, board: &str) -> String {
    format!(
        "{HEAD}record State {{ starts: int = 0 }}\n\
pub builder P {{ x: int = 0 }}\n\
pub language P {{\n\
  fn init(p: P) -> State {{ return State() }}\n\
  fn step(st: inout State, p: P, s: [Started max 1]) {{ for x in s {{ st.starts += 1 }} }}\n\
}}\n\
pub let prog = P()\n\
pub ui P {{\n{ui}  /// Board\n  fn board(st: State, p: P, v: View) -> Node {{ return {board} }}\n}}\n"
    )
}

const PLAIN: &str = "el(.div, .(), [text(\"starts {st.starts}\")])";

#[test]
fn no_control_plays_started() {
    let d = Dir::new("started-control");
    let sends = "el(.button, .(on: send(s, Started())), [text(\"starts {st.starts}\")])";
    for (name, board) in [("plain.bench", PLAIN), ("sends.bench", sends)] {
        d.put(name, &counts("  /// Again\n  control s = .record\n", board));
        let o = d.wb(&["bench", "check", name], "");
        assert_eq!(o.status.code(), Some(1), "{}", out(&o));
        assert!(
            out(&o).contains("`Started` is the run's own") && out(&o).contains("record Go {}"),
            "{}",
            out(&o)
        );
    }
    d.put("p.bench", &counts("", PLAIN));
    let o = d.ok(&["run", "p.bench"], "wait for=1\nprint pane=board\n");
    assert!(o.contains("starts 1"), "{o}");
}

/// Sends a record with no fields when pressed, on a port and on a Control of its own.
const SENDER: &str = "bench 1\nuse view { Node, View, el, send, text }\nrecord Ping {}\nrecord State { n: int = 0 }\n\
export builder A { x: int = 0 }\npub language A {\n  fn init(p: A) -> State { return State() }\n\
  fn step(st: inout State, p: A, go: [Ping max 1], pings: inout [Ping max 1]) { for g in go { pings.push(Ping()) } }\n}\n\
pub ui A {\n  /// Go\n  control go = .record\n  /// Board\n  fn board(st: State, p: A, v: View) -> Node { return el(.div, .(), [text(\"{st.n}\")]) }\n}\n";

const TAKER: &str = "bench 1\nuse host { Started }\nuse view { Node, View, el, text }\nrecord State { starts: int = 0 }\n\
export builder B { x: int = 0 }\npub language B {\n  fn init(p: B) -> State { return State() }\n\
  fn step(st: inout State, p: B, s: [Started max 1]) { for x in s { st.starts += 1 } }\n}\n\
pub ui B {\n  /// Board\n  fn board(st: State, p: B, v: View) -> Node { return el(.div, .(), [text(\"starts {st.starts}\")]) }\n}\n";

#[test]
fn no_wire_feeds_started() {
    let d = Dir::new("started-wire");
    package(&d, "asend", SENDER);
    package(&d, "btake", TAKER);
    let bench = |wire: &str| {
        format!(
            "bench 1\nuse workbench {{ Workbench }}\nuse asend {{ A }}\nuse btake {{ B }}\nlet a = A()\nlet b = B()\n\
             pub let w = Workbench()\n  .part(a)\n  .part(b)\n{wire}  .show(.row(items: [(1, a.view.board), (1, b.view.board)]))\n"
        )
    };
    for wire in [
        "  .wire(from: a.out.pings, to: b.in.s)\n",
        "  .wire(from: page.out[\"a.go\"], to: b.in.s)\n",
    ] {
        d.put("bench.bench", &bench(wire));
        let o = d.wb(&["check", "bench.bench"], "");
        assert_eq!(o.status.code(), Some(1), "{wire}{}", out(&o));
        assert!(
            out(&o).contains("`Started`, which the run alone gives"),
            "{wire}{}",
            out(&o)
        );
    }
    d.put("bench.bench", &bench(""));
    d.ok(&["check", "bench.bench"], "");
    let o = d.ok(&["run", "bench.bench"], "wait for=1\nprint pane=b.board\n");
    assert!(o.contains("starts 1"), "{o}");
}
