//! Review probes for the `Ask` slice (RlpcJ2).

use crate::run_fetch::{Dir, out, workbench};

const BOTH: &str = r#"bench 1
use host { Model, Tier, Ask, Answered, Endpoint, Fetch, Fetched, Started }
use view { Node, View, el, text }

let api: Endpoint = Endpoint(origin: "https://rates.example")
let ai: Model = Model()
let spare: Model? = Model(tier: .fast, search: true)

record Go { n: int = 1, fmt: bool = false }
record State { said: String = "" }
pub builder Both { x: int = 0 }
pub language Both {
  fn init(p: Both) -> State { return State() }
  fn step(st: inout State, p: Both, started: [Started max 1], go: [Go max 4], calls: inout [Fetch max 80], got: [Fetched max 80], asks: inout [Ask max 80], answers: [Answered max 80]) {
    for s in started {
      asks.push(Ask(to: ai, messages: [.(from: .user, text: "héllo ☃ \" \\ \n")], tag: "start"))
    }
    for g in go {
      for i in 0 ..< g.n {
        calls.push(Fetch(to: api, path: "/a", tag: "f"))
        asks.push(Ask(to: ai, messages: [.(from: .user, text: "q")], format: if g.fmt { .json } else { .text }, tag: "a"))
        if spare != none { asks.push(Ask(to: spare, messages: [.(from: .user, text: "s")], tag: "spare")) }
      }
    }
    for f in got {
      match f {
        .done(request, response) => st.said = st.said + "F"
        .refused(request, why) => st.said = st.said + "f"
        .failed(request, why) => st.said = st.said + "!"
      }
    }
    for a in answers {
      match a {
        .done(request, answer) => st.said = st.said + "<" + answer.text + ">"
        .refused(request, why) => st.said = st.said + "a"
        .failed(request, why) => st.said = st.said + "?"
      }
    }
  }
  fn text(st: State, p: Both) -> String { return st.said }
}
pub let both = Both()

pub ui Both {
  /// Ask
  control go = .record
  /// Board
  fn board(st: State, p: Both, v: View) -> Node { return el(.div, .(), [text(st.said)]) }
}
"#;

const ROWS: &str = r#"[
  {"request": "ask", "tag": "start", "outcome": "done", "text": "☃ \"q\"", "truncated": true},
  {"request": "ask", "tag": "a", "outcome": "done", "text": "one"},
  {"request": "ask", "tag": "spare", "outcome": "failed", "why": "no"},
  {"request": "ask", "tag": "a", "outcome": "done", "text": "x [1, 2] y"},
  {"request": "ask", "tag": "spare", "outcome": "refused", "why": "declined"},
  {"request": "fetch", "outcome": "done", "status": 200},
  {"request": "fetch", "outcome": "failed", "why": "down"}
]"#;

#[test]
fn a_fetch_and_asks_together_replay_on_every_engine_and_from_the_record() {
    let d = Dir::new("revc-both");
    d.put("both.bench", BOTH);
    d.put("rows.json", ROWS);
    let script = "control name=go\ncontrol name=go fmt=true\nwait for=1\nrecord file=rec.json\n";
    let a = d.ok(&["run", "both.bench", "--responses", "rows.json"], script);
    println!("{a}");
    for engine in ["tree", "ir", "lir", "wasm", "c"] {
        let o = d.wb(
            &[
                "bench",
                "play",
                "both.bench",
                "--replay",
                "rec.json",
                "--engine",
                engine,
            ],
            "",
        );
        println!("{engine}: {:?} {}", o.status.code(), out(&o));
        assert_eq!(o.status.code(), Some(0), "{engine}");
    }
    let b = d.ok(&["run", "both.bench", "--responses", "rec.json"], script);
    let last = |s: &str| {
        s.lines()
            .filter(|l| l.contains("answer") || l.contains("state"))
            .map(str::to_string)
            .collect::<Vec<_>>()
    };
    assert_eq!(last(&a), last(&b));
}

#[test]
fn a_workbench_asks_records_replays_and_lists_both_models() {
    let d = Dir::new("revc-bench");
    workbench(&d, "both", BOTH, "Both");
    let o = d.ok(&["check", "bench.bench"], "");
    println!("{o}");
    assert!(o.contains("host.model balanced, host.model fast with search"), "{o}");
    let script = "respond to=one.asks outcome=done text=zero\nwait for=1\nrecord file=rec.json\n";
    let o = d.wb(&["run", "bench.bench"], script);
    println!("{}", out(&o));
    assert_eq!(o.status.code(), Some(0));
    for engine in ["tree", "c", "wasm"] {
        let o = d.wb(&["play", "bench.bench", "--replay", "rec.json", "--engine", engine], "");
        println!("{engine}: {}", out(&o));
        assert_eq!(o.status.code(), Some(0), "{engine}");
    }
    let o = d.wb(&["run", "bench.bench", "--responses", "rec.json"], "wait for=1\n");
    println!("{}", out(&o));
    assert_eq!(o.status.code(), Some(0));
}

#[test]
fn more_than_the_most_of_one_command_all_get_one_outcome() {
    let d = Dir::new("revc-many");
    d.put("both.bench", BOTH);
    let o = d.wb(&["run", "both.bench"], "control name=go n=40\nrecord file=rec.json\n");
    let text = out(&o);
    let tail: String = text.lines().rev().take(12).collect::<Vec<_>>().join("\n");
    println!("{:?}\n{tail}", o.status.code());
    println!(
        "outcomes asks={} fetches={}",
        text.matches("input answers .").count(),
        text.matches("input got .").count()
    );
    assert_eq!(o.status.code(), Some(0));
    assert_eq!(text.matches("input answers .").count(), 81, "one outcome for each ask");
    assert_eq!(text.matches("input got .").count(), 40);
}

#[test]
fn an_edit_that_raises_the_model_headless_is_not_asked() {
    let d = Dir::new("revc-edit");
    d.put("both.bench", BOTH);
    let o = d.wb(
        &["run", "both.bench"],
        "edit file=both.bench find=\"let ai: Model = Model()\" with=\"let ai: Model = Model(tier: .best)\"\nrespond to=asks outcome=done text=up\ncontrol name=go\n",
    );
    println!("{}", out(&o));
    assert!(
        !out(&o).contains(".done(request: Ask(to: Model(tier: .best)"),
        "{}",
        out(&o)
    );
}

const GROW: &str = r#"bench 1
use host { Model, Ask, Answered }
use view { Node, View, el, text }

pub builder Grow { x: int = 0 }

record Go { n: int = 0 }
record State { said: String = "" }
pub language Grow {
  fn init(p: Grow) -> State { return State() }
  fn step(st: inout State, p: Grow, go: [Go max 4], asks: inout [Ask max 4], got: [Answered max 4]) {
    for g in go { asks.push(Ask(to: ai, messages: [.(from: .user, text: "hi")])) }
    for a in got {
      st.said = match a {
        .done(request, answer) => "done " + answer.text
        .refused(request, why) => "refused {why}"
        .failed(request, why) => "failed " + why
      }
    }
  }
  fn text(st: State, p: Grow) -> String { return st.said }
}
let deep = param(0, in: 0...1)
let ai: Model = Model(search: deep.value > 0)
pub let grow = Grow()

pub ui Grow {
  /// Ask
  control go = .record
  /// Board
  fn board(st: State, p: Grow, v: View) -> Node { return el(.div, .(), [text(st.said)]) }
}
"#;

/// A param that turns search on, then each way to start the run over.
#[test]
fn a_param_that_turns_search_on_is_not_asked_after_a_reopen() {
    let d = Dir::new("revc-reopen");
    d.put("grow.bench", GROW);
    for reopen in [
        "program open name=grow",
        "edit file=grow.bench find=\"max 4], got\" with=\"max 5], got\"",
        "seed n=3",
    ] {
        let o = d.wb(
            &["run", "grow.bench"],
            &format!("set param=deep value=1\n{reopen}\nrespond to=asks outcome=done text=ok\ncontrol name=go\n"),
        );
        let t = out(&o);
        println!("--- {reopen}: {:?}", o.status.code());
        for l in t
            .lines()
            .filter(|l| l.contains("effect asks") || l.contains("input got") || l.starts_with("error"))
        {
            println!("{l}");
        }
        assert!(
            !t.contains(".done(request: Ask(to: Model(tier: .balanced, search: true)"),
            "{t}"
        );
    }
}

/// Prose around a JSON object whose string holds a fence: the object is what the model wrote as its value.
#[test]
fn json_takes_a_fence_from_inside_a_string_of_the_object() {
    let d = Dir::new("revc-fence");
    d.put("both.bench", BOTH);
    d.put(
        "rows.json",
        r#"[{"request": "ask", "tag": "a", "outcome": "done", "text": "Here: {\"label\": \"set ```true``` to pay\"}"}]"#,
    );
    let o = d.wb(
        &["run", "both.bench", "--responses", "rows.json"],
        "control name=go fmt=true\n",
    );
    let t = out(&o);
    let line = t.lines().find(|l| l.contains("tag: \"a\"), answer:")).unwrap_or(&t);
    assert!(line.contains("text: \"{\\\"label\\\""), "{line}");
}

const MANY: &str = r#"bench 1
use host { Model, Ask, Answered }
use view { Node, View, el, text }

let ai: Model = Model(tier: .fast)

record Go { n: int = 700 }
record State { done: int = 0 }
pub builder Many { x: int = 0 }
pub language Many {
  fn init(p: Many) -> State { return State() }
  fn step(st: inout State, p: Many, go: [Go max 4], asks: inout [Ask max 1000], got: [Answered max 1000]) {
    for g in go {
      for i in 0 ..< g.n { asks.push(Ask(to: ai, messages: [.(from: .user, text: "doc {i}")])) }
    }
    for a in got { st.done += 1 }
  }
  fn text(st: State, p: Many) -> String { return "{st.done}" }
}
pub let many = Many()

pub ui Many {
  /// Sort
  control go = .record
  /// Board
  fn board(st: State, p: Many, v: View) -> Node { return el(.div, .(), [text("{st.done}")]) }
}
"#;

/// A classifier that sends 700 documents at once, each with an answer waiting in the response file.
#[test]
fn seven_hundred_asks_at_once_each_get_an_outcome() {
    let d = Dir::new("revc-700");
    d.put("many.bench", MANY);
    let row = r#"{"request": "ask", "outcome": "done", "text": "ok"}"#;
    d.put("rows.json", &format!("[{}]", vec![row; 700].join(",")));
    let o = d.wb(&["run", "many.bench", "--responses", "rows.json"], "control name=go\n");
    let t = out(&o);
    for l in t
        .lines()
        .filter(|l| l.starts_with("error") || l.contains("unanswered") || l.contains("one command") || l.contains("N0"))
    {
        println!("{l}");
    }
    println!("answered {}", t.matches("input got .").count());
    assert_eq!(t.matches("input got .").count(), 700);
}
