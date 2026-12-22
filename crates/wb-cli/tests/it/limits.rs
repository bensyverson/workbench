//! A destination's limit, headless (bench/HOST.md `[host.limit]`): the same count as the page's on the simulated clock
//! that `now` moves, what `wb check` says of a limit, and records from before limits. Every case runs the binary on temp
//! folders.

use crate::run_fetch::{Dir, out, workbench};

/// A feed reader that asks for a summary of each thing it reads: a GET and an ask a click.
const FEED: &str = r#"bench 1
use host { Endpoint, Model, Fetch, Fetched, Ask, Answered, get }
use view { Node, View, el, text }

let api: Endpoint = Endpoint(origin: "https://feed.example", limit: .(perHour: 2, perDay: 3))
let ai: Model = Model(limit: .(perHour: 1))

record Go { n: int = 0 }
record State { said: String = "" }
pub builder Feed { x: int = 0 }
pub language Feed {
  fn init(p: Feed) -> State { return State() }
  fn step(st: inout State, p: Feed, go: [Go max 4], fetches: inout [Fetch max 4], got: [Fetched max 4], asks: inout [Ask max 4], answers: [Answered max 4]) {
    for g in go {
      fetches.push(api.get("/items", "items"))
      if g.n == 1 { asks.push(Ask(to: ai, messages: [.(from: .user, text: "sum up")])) }
    }
    for a in got {
      match a {
        .done(request, response) => st.said = st.said + "|fetched"
        .refused(request, why) => st.said = st.said + "|fetch {why}"
        .failed(request, why) => st.said = st.said + "|failed " + why
      }
    }
    for a in answers {
      match a {
        .done(request, answer) => st.said = st.said + "|asked"
        .refused(request, why) => st.said = st.said + "|ask {why}"
        .failed(request, why) => st.said = st.said + "|failed " + why
      }
    }
  }
  fn text(st: State, p: Feed) -> String { return st.said }
}
pub let feed = Feed()

pub ui Feed {
  /// Read
  control go = .record
  /// Board
  fn board(st: State, p: Feed, v: View) -> Node { return el(.div, .(), [text(st.said)]) }
}
"#;

const ANSWERS: &str = r#"[
  {"request": "fetch", "outcome": "done", "status": 200},
  {"request": "fetch", "outcome": "done", "status": 200},
  {"request": "fetch", "outcome": "done", "status": 200},
  {"request": "fetch", "outcome": "done", "status": 200},
  {"request": "ask", "outcome": "done", "text": "one"},
  {"request": "ask", "outcome": "done", "text": "two"}
]"#;

fn dir(name: &str) -> Dir {
    let d = Dir::new(&format!("limits-{name}"));
    d.put("feed.bench", FEED);
    d.put("answers.json", ANSWERS);
    d
}

const RUN: [&str; 4] = ["run", "feed.bench", "--responses", "answers.json"];

#[test]
fn a_request_past_a_limit_is_refused_until_the_window_lets_go() {
    let d = dir("window");
    let script = "control name=go n=1\ncontrol name=go n=1\ncontrol name=go\n\
         expect text=feed value=\"|fetched|asked|ask limited|fetched|fetch limited\"\n\
         now at=2026-01-01T13:02:00Z\ncontrol name=go n=1\n\
         expect text=feed has=\"|fetched|asked\"\n\
         now at=2026-01-01T15:00:00Z\ncontrol name=go\n\
         expect text=feed has=\"|fetched|asked|fetch limited\"\n\
         now at=2026-01-02T12:05:00Z\ncontrol name=go\n\
         expect text=feed has=\"|fetch limited|fetched\"\n\
         record file=rec.json\n";
    d.ok(&RUN, script);
    // the outcomes replay from the record on both engines
    d.ok(&["bench", "play", "feed.bench", "--replay", "rec.json"], "");
    d.ok(
        &["bench", "play", "feed.bench", "--replay", "rec.json", "--engine", "c"],
        "",
    );
}

#[test]
fn a_clock_set_back_frees_nothing() {
    let d = dir("back");
    let script = "control name=go\ncontrol name=go\nnow at=2025-12-01T00:00:00Z\ncontrol name=go\n\
         expect text=feed value=\"|fetched|fetched|fetch limited\"\n\
         now at=2025-12-01T01:02:00Z\ncontrol name=go\n\
         expect text=feed value=\"|fetched|fetched|fetch limited|fetched\"\n";
    d.ok(&RUN, script);
}

#[test]
fn respond_plays_a_place_past_its_limit() {
    let d = dir("respond");
    let o = d.ok(
        &["run", "feed.bench"],
        "respond to=fetches outcome=refused why=limited\ncontrol name=go\nexpect text=feed value=\"|fetch limited\"\n",
    );
    assert!(o.contains("why: .limited"), "{o}");
    d.put(
        "no.json",
        r#"[{"request": "fetch", "outcome": "refused", "why": "limited"}]"#,
    );
    d.ok(
        &["run", "feed.bench", "--responses", "no.json"],
        "control name=go\nexpect text=feed value=\"|fetch limited\"\n",
    );
}

/// A part that asks for more than its limits as it opens.
const EAGER: &str = r#"bench 1
use host { Endpoint, Model, Fetch, Fetched, Ask, Answered, Started, get }
use view { Node, View, el, text }

let api: Endpoint = Endpoint(origin: "https://feed.example", limit: .(perHour: 2))
let ai: Model = Model(limit: .(perHour: 1))

record State { said: String = "" }
pub builder Eager { x: int = 0 }
pub language Eager {
  fn init(p: Eager) -> State { return State() }
  fn step(st: inout State, p: Eager, s: [Started max 1], fetches: inout [Fetch max 4], got: [Fetched max 4], asks: inout [Ask max 4], answers: [Answered max 4]) {
    for x in s {
      for i in 0 ..< 3 { fetches.push(api.get("/items/{i}", "items")) }
      for i in 0 ..< 2 { asks.push(Ask(to: ai, messages: [.(from: .user, text: "sum up")])) }
    }
    for a in got {
      match a {
        .done(request, response) => st.said = st.said + "|fetched"
        .refused(request, why) => st.said = st.said + "|fetch {why}"
        .failed(request, why) => st.said = st.said + "|failed " + why
      }
    }
    for a in answers {
      match a {
        .done(request, answer) => st.said = st.said + "|asked"
        .refused(request, why) => st.said = st.said + "|ask {why}"
        .failed(request, why) => st.said = st.said + "|failed " + why
      }
    }
  }
  fn text(st: State, p: Eager) -> String { return st.said }
}
pub let eager = Eager()

pub ui Eager {
  /// Board
  fn board(st: State, p: Eager, v: View) -> Node { return el(.div, .(), [text(st.said)]) }
}
"#;

#[test]
fn a_workbenchs_parts_are_limited_too() {
    let d = dir("parts");
    workbench(&d, "eager", EAGER, "Eager");
    let o = d.ok(
        &["run", "bench.bench", "--responses", "answers.json"],
        "wait for=1\nexpect state=one.said has=\"limited\"\n",
    );
    assert_eq!(o.matches("input one.got .refused").count(), 1, "{o}");
    assert_eq!(o.matches("input one.answers .refused").count(), 1, "{o}");
    assert_eq!(o.matches("input one.got .done").count(), 2, "{o}");
}

#[test]
fn wb_check_names_each_limit() {
    let d = dir("check");
    workbench(&d, "feed", FEED, "Feed");
    let o = d.ok(&["check", "bench.bench"], "");
    assert!(
        o.contains("uses: host.net.call https://feed.example, at most 2 an hour and 3 a day, host.model balanced, at most 1 an hour\n"),
        "{o}"
    );
    let o = d.ok(&["check", "bench.bench", "--json"], "");
    for want in [
        r#""host.net.call":[{"limit":{"perDay":3,"perHour":2},"origin":"https://feed.example"}]"#,
        r#""host.model":[{"limit":{"perHour":1},"search":false,"tier":"balanced"}]"#,
    ] {
        assert!(o.contains(want), "{o}");
    }
}

#[test]
fn a_limit_below_one_is_refused_by_wb_check_and_at_a_runs_start() {
    for (name, bad) in [
        ("zero", ("perHour: 2", "perHour: 0")),
        ("negative", ("perDay: 3", "perDay: -1")),
        ("model", ("perHour: 1)", "perHour: 0)")),
    ] {
        let d = Dir::new(&format!("limits-bad-{name}"));
        let text = FEED.replace(bad.0, bad.1);
        d.put("feed.bench", &text);
        let o = d.wb(&["run", "feed.bench"], "diagnostics\nwait for=1\n");
        assert!(!o.status.success(), "{}", out(&o));
        assert!(
            out(&o).contains("N022") && out(&o).contains("a limit is at least 1"),
            "{}",
            out(&o)
        );
        workbench(&d, "feed", &text, "Feed");
        let o = d.wb(&["check", "bench.bench"], "");
        assert_eq!(o.status.code(), Some(1), "{}", out(&o));
        assert!(out(&o).contains("a limit is at least 1"), "{}", out(&o));
    }
}

/// Written by `wb run` of the kit before destinations had a `limit`.
const BEFORE: &str = include_str!("../fixtures/before-limits/old.bench");
const BEFORE_RECORD: &str = include_str!("../fixtures/before-limits/old.json");

#[test]
fn a_record_from_before_limits_replays_on_both_engines_and_is_a_response_file() {
    let d = Dir::new("limits-before");
    d.put("old.bench", BEFORE);
    d.put("old.json", BEFORE_RECORD);
    assert!(!BEFORE_RECORD.contains("limit"));
    d.ok(&["bench", "play", "old.bench", "--replay", "old.json"], "");
    d.ok(
        &["bench", "play", "old.bench", "--replay", "old.json", "--engine", "c"],
        "",
    );
    d.ok(
        &["run", "old.bench", "--responses", "old.json"],
        "control name=go\nexpect state=said value=\"|fetched 200 body text|answered yes\"\n",
    );
}

/// A Program that asks again whatever it is told.
const RETRY: &str = r#"bench 1
use host { Endpoint, Fetch, Fetched, get }
use view { Node, View, el, text }

let api: Endpoint = Endpoint(origin: "https://a.example", limit: .(perHour: 1))

record Go { n: int = 0 }
record State { said: int = 0, left: int = -1 }
pub builder Retry { x: int = 0 }
pub language Retry {
  fn init(p: Retry) -> State { return State() }
  fn step(st: inout State, p: Retry, go: [Go max 4], asks: inout [Fetch max 4], got: [Fetched max 4]) {
    for g in go {
      st.left = g.n
      asks.push(api.get("/r", "a"))
    }
    for a in got {
      st.said += 1
      if st.left != 0 {
        st.left -= 1
        asks.push(api.get("/r", "a"))
      }
    }
  }
  fn text(st: State, p: Retry) -> String { return "{st.said}" }
}
pub let retry = Retry()

pub ui Retry {
  /// Go
  control go = .record
  /// Board
  fn board(st: State, p: Retry, v: View) -> Node { return el(.div, .(), [text("{st.said}")]) }
}
"#;

#[test]
fn a_program_that_asks_again_for_ever_ends_the_script_with_what_is_unanswered() {
    let d = Dir::new("limits-spin");
    d.put("retry.bench", RETRY);
    let o = d.wb(
        &["run", "retry.bench"],
        "respond to=asks outcome=done\ncontrol name=go n=-1\nprint text=retry\n",
    );
    let said = out(&o);
    assert!(!o.status.success(), "{said}");
    assert!(said.contains("answers the run made itself"), "{said}");
    assert!(said.contains("still unanswered when the script ended"), "{said}");
}

#[test]
fn a_long_chain_of_refusals_that_ends_is_answered_to_its_end() {
    let d = Dir::new("limits-chain");
    d.put("retry.bench", RETRY);
    // one answered, then 150 refused by the limit: past one run of 64, and under the script's last rounds
    d.ok(
        &["run", "retry.bench"],
        "respond to=asks outcome=done\ncontrol name=go n=150\nwait for=1\nrecord file=rec.json\n",
    );
}

#[test]
fn a_record_serves_as_a_response_file_after_a_limit_is_added_or_changed() {
    let d = Dir::new("limits-changed");
    d.put("old.bench", BEFORE);
    d.put("old.json", BEFORE_RECORD);
    for limit in ["perHour: 100", "perDay: 7"] {
        let changed = BEFORE
            .replace(
                "origin: \"https://a.example\"",
                &format!("origin: \"https://a.example\", limit: .({limit})"),
            )
            .replace("Model = Model()", &format!("Model = Model(limit: .({limit}))"));
        d.put("old.bench", &changed);
        d.ok(
            &["run", "old.bench", "--responses", "old.json"],
            "control name=go\nexpect state=said value=\"|fetched 200 body text|answered yes\"\n",
        );
    }
}

#[test]
fn a_record_holding_a_limited_outcome_is_a_response_file_for_the_same_script() {
    let d = dir("record-limited");
    d.put(
        "two.json",
        r#"[{"request": "fetch", "outcome": "done", "status": 201},
            {"request": "fetch", "outcome": "done", "status": 202}]"#,
    );
    let one = FEED.replace("perHour: 2, perDay: 3", "perHour: 1").replace(
        "st.said = st.said + \"|fetched\"",
        "st.said = st.said + \"|{response.status}\"",
    );
    d.put("feed.bench", &one);
    let script = "control name=go\ncontrol name=go\nnow at=2026-01-01T13:02:00Z\ncontrol name=go\n\
         expect text=feed value=\"|201|fetch limited|202\"\n";
    d.ok(
        &["run", "feed.bench", "--responses", "two.json"],
        &format!("{script}record file=rec.json\n"),
    );
    d.ok(&["run", "feed.bench", "--responses", "rec.json"], script);
}

#[test]
fn a_recorded_limited_outcome_answers_where_the_runs_limit_does_not_refuse() {
    let d = dir("recorded-rate");
    d.put(
        "no.json",
        r#"[{"request": "fetch", "outcome": "refused", "why": "limited"}]"#,
    );
    d.ok(
        &["run", "feed.bench", "--responses", "no.json"],
        "control name=go\nrecord file=rec.json\n",
    );
    d.ok(
        &["run", "feed.bench", "--responses", "rec.json"],
        "control name=go\nexpect text=feed value=\"|fetch limited\"\n",
    );
}
