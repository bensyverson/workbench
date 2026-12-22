//! `wb run --policy <file>` (bench/HOST.md `[host.policy]`): a place with nobody to ask. A write the file does not
//! allow is `.refused(why: .declined)`, even where a response would answer it. Every case runs the binary on temp
//! folders.

use crate::run_fetch::{Dir, out};

/// A watcher with one standing POST, and a POST elsewhere and a GET beside it, all at the start.
const WATCH: &str = r#"bench 1
use host { Endpoint, Fetch, Fetched, Started, get }
use view { Node, View, el, text }

let hook: Endpoint = Endpoint(origin: "https://hook.example")

record State { said: String = "" }
pub builder Watch { x: int = 0 }
pub language Watch {
  fn init(p: Watch) -> State { return State() }
  fn step(st: inout State, p: Watch, s: [Started max 1], asks: inout [Fetch max 4], got: [Fetched max 4]) {
    for x in s {
      asks.push(Fetch(to: hook, method: .post, path: "/notify", query: [.(name: "n", value: "1")], body: "up".utf8, tag: "n"))
      asks.push(Fetch(to: hook, method: .post, path: "/delete", tag: "d"))
      asks.push(hook.get("/status", "s"))
    }
    for a in got {
      st.said = st.said + match a {
        .done(request, response) => "|{request.tag} done"
        .refused(request, why) => "|{request.tag} {why}"
        .failed(request, why) => "|{request.tag} {why}"
      }
    }
  }
  fn text(st: State, p: Watch) -> String { return st.said }
}
pub let watch = Watch()

pub ui Watch {
  /// Board
  fn board(st: State, p: Watch, v: View) -> Node { return el(.div, .(), [text(st.said)]) }
}
"#;

const ANSWERS: &str = r#"[
  {"request": "fetch", "method": "post", "path": "/notify", "outcome": "done", "status": 200},
  {"request": "fetch", "method": "post", "path": "/delete", "outcome": "done", "status": 200},
  {"request": "fetch", "method": "get", "outcome": "done", "status": 200}
]"#;

const ONE_ROW: &str = r#"{"allow": [
  {"request": "fetch", "to": "https://hook.example", "method": "post", "path": "/notify"}
]}"#;

fn dir(name: &str, policy: &str) -> Dir {
    let d = Dir::new(&format!("policy-{name}"));
    d.put("watcher.bench", WATCH);
    d.put("rows.json", ANSWERS);
    d.put("policy.json", policy);
    d
}

const RUN: [&str; 6] = [
    "run",
    "watcher.bench",
    "--responses",
    "rows.json",
    "--policy",
    "policy.json",
];

fn script() -> &'static str {
    "wait for=1\nprint\n"
}

#[test]
fn a_row_allows_one_post_and_a_post_to_another_path_is_declined() {
    let d = dir("row", ONE_ROW);
    let o = d.ok(&RUN, script());
    assert!(o.contains("|n done") && o.contains("|s done"), "{o}");
    assert!(o.contains("|d declined") && !o.contains("|d done"), "{o}");
    // the note says which, and the exit code is not changed by it
    let notes: Vec<&str> = o.lines().filter(|l| l.contains("policy")).collect();
    assert!(
        notes.len() == 1 && notes[0].contains("note ") && notes[0].contains("/delete"),
        "{o}"
    );
}

#[test]
fn without_a_policy_the_rows_answer_every_write() {
    let d = dir("none", ONE_ROW);
    let o = d.ok(&["run", "watcher.bench", "--responses", "rows.json"], script());
    assert!(
        o.contains("|n done") && o.contains("|d done") && o.contains("|s done"),
        "{o}"
    );
}

#[test]
fn an_empty_policy_declines_every_write_and_no_read() {
    let d = dir("empty", r#"{"allow": []}"#);
    let o = d.ok(&RUN, script());
    assert!(
        o.contains("|n declined") && o.contains("|d declined") && o.contains("|s done"),
        "{o}"
    );
}

#[test]
fn a_row_without_a_method_or_a_path_allows_any_and_another_origin_none() {
    let d = dir(
        "wide",
        r#"{"allow": [{"request": "fetch", "to": "https://hook.example"}]}"#,
    );
    let o = d.ok(&RUN, script());
    assert!(o.contains("|n done") && o.contains("|d done"), "{o}");
    let d = dir(
        "other",
        r#"{"allow": [{"request": "fetch", "to": "https://other.example"}]}"#,
    );
    let o = d.ok(&RUN, script());
    assert!(o.contains("|n declined") && o.contains("|d declined"), "{o}");
    let d = dir(
        "method",
        r#"{"allow": [{"request": "fetch", "to": "https://hook.example", "method": "put"}]}"#,
    );
    let o = d.ok(&RUN, script());
    assert!(o.contains("|n declined") && o.contains("|d declined"), "{o}");
}

#[test]
fn a_respond_queued_for_the_port_does_not_allow_a_write() {
    let d = dir("respond", r#"{"allow": []}"#);
    let o = d.ok(
        &["run", "watcher.bench", "--policy", "policy.json"],
        "respond to=asks outcome=done status=200\nrespond to=asks outcome=done status=201\n",
    );
    assert_eq!(o.matches("why: .declined").count(), 2, "{o}");
    // the read takes the first response: a declined write used none
    assert!(o.contains("status: 200") && !o.contains("status: 201"), "{o}");
}

#[test]
fn a_policy_that_does_not_read_exits_4_before_anything_runs() {
    let bad = [
        ("json", "nope", "JSON"),
        ("list", "[]", "object"),
        ("no-allow", "{}", "allow"),
        ("top-key", r#"{"allow": [], "limit": 1}"#, "limit"),
        (
            "row-key",
            r#"{"allow": [{"request": "fetch", "to": "https://a.example", "query": "x"}]}"#,
            "query",
        ),
        ("no-request", r#"{"allow": [{"to": "https://a.example"}]}"#, "request"),
        (
            "ask",
            r#"{"allow": [{"request": "ask", "to": "https://a.example"}]}"#,
            "request",
        ),
        ("no-to", r#"{"allow": [{"request": "fetch"}]}"#, "to"),
        (
            "origin",
            r#"{"allow": [{"request": "fetch", "to": "https://a.example/x"}]}"#,
            "origin",
        ),
        (
            "method",
            r#"{"allow": [{"request": "fetch", "to": "https://a.example", "method": "POST"}]}"#,
            "method",
        ),
        (
            "path",
            r#"{"allow": [{"request": "fetch", "to": "https://a.example", "path": "x"}]}"#,
            "path",
        ),
        (
            "type",
            r#"{"allow": [{"request": "fetch", "to": "https://a.example", "path": 1}]}"#,
            "path",
        ),
    ];
    for (name, policy, says) in bad {
        let d = dir(name, policy);
        let o = d.wb(&RUN, script());
        assert_eq!(o.status.code(), Some(4), "{name}: {}", out(&o));
        assert!(
            out(&o).contains("--policy") && out(&o).contains(says),
            "{name}: {}",
            out(&o)
        );
        assert!(!out(&o).contains("> "), "{name} ran: {}", out(&o));
    }
    let d = dir("missing", ONE_ROW);
    let o = d.wb(&["run", "watcher.bench", "--policy", "not-there.json"], "");
    assert_eq!(o.status.code(), Some(4), "{}", out(&o));
}
