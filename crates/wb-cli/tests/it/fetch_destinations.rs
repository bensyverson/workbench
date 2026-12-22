//! Where a fetch may go (bench/HOST.md `[host.destination]`): a run is locked to the endpoints of the Program as it
//! was opened, the ones `wb check` lists; an `Endpoint` or `Secret` constant no place would call stops the Program
//! from opening. Every case runs the binary on temp folders.

use crate::run_fetch::{Dir, out, package, workbench};

const HEAD: &str = "bench 1\n\
use host { Auth, Endpoint, Fetch, Fetched, Secret, Started, get }\n\
use view { Node, View, el, send, text }\n";

/// A part whose builder holds the endpoint, asking it once a press.
const ASKS: &str = "bench 1\n\
use host { Endpoint, Fetch, Fetched, get }\n\
use view { Node, View, el, send, text }\n\
record Go { x: int = 0 }\n\
record State { said: String = \"\" }\n\
export builder P { api: Endpoint, knob: Param<int> }\n\
pub language P {\n\
  fn init(p: P) -> State { return State() }\n\
  fn step(st: inout State, p: P, go: [Go max 4], asks: inout [Fetch max 4], got: [Fetched max 4]) {\n\
    for g in go { asks.push(p.api.get(\"/x\", \"\")) }\n\
  }\n\
}\n\
pub ui P {\n\
  /// Ask\n  control go = .record\n\
  /// Board\n  fn board(st: State, p: P, v: View) -> Node { return el(.button, .(on: send(go, Go(x: 1))), [text(\"press\")]) }\n\
}\n";

/// Two parts and a param wire: `source`'s output moves the slider `region`, which `caller`'s endpoint is made from.
const WIRE_SOURCE: &str = r#"bench 1
use host { Started }
use view { Node, View, el, text }

record SourceState { out code: int = 0 }
export builder Source { x: int = 0 }
pub language Source {
  fn init(p: Source) -> SourceState { return SourceState() }
  fn step(st: inout SourceState, p: Source, s: [Started max 1]) {
    for x in s { st.code = 123456789 }
  }
  fn text(st: SourceState, p: Source) -> String { return "{st.code}" }
}
pub ui Source {
  /// Board
  fn board(st: SourceState, p: Source, v: View) -> Node { return el(.div, .(), [text("{st.code}")]) }
}
"#;

const WIRE_CALLER: &str = r#"bench 1
use host { Endpoint, Fetch, Fetched, get }
use view { Node, View, el, text }

record State { n: int = 0, said: String = "" }
export builder Caller { api: [Endpoint max 4] = [], knob: Param<int> }
pub language Caller {
  fn clock(p: Caller) -> Clock { return .tick(seconds: 1.0) }
  fn init(p: Caller) -> State { return State() }
  fn step(st: inout State, p: Caller, asks: inout [Fetch max 4], got: [Fetched max 4]) {
    st.n += 1
    if st.n < 5 { for e in p.api { asks.push(e.get("/x", "")) } }
    for a in got {}
  }
  fn text(st: State, p: Caller) -> String { return "{st.n}" }
}
pub ui Caller {
  /// Board
  fn board(st: State, p: Caller, v: View) -> Node { return el(.div, .(), [text("{st.n}")]) }
}
"#;

fn many() -> String {
    format!(
        "[{}]",
        [r#"{"request": "fetch", "outcome": "done", "status": 200}"#; 8].join(",")
    )
}

/// The workbench of [`ASKS`], its endpoint made from the param `n`; `show` is what it shows.
fn moved(d: &Dir, show: &str) {
    package(d, "prog", ASKS);
    d.put(
        "bench.bench",
        &format!(
            "bench 1\nuse workbench {{ Workbench }}\nuse prog {{ P }}\n\nlet n = param(1, in: 0...9)\n\
             let one = P().knob(n).api(origin: \"https://h{{n.value}}.example\")\n\
             pub let w = Workbench()\n  .part(one)\n  .show({show})\n"
        ),
    );
    d.put("rows.json", &many());
}

/// A press, the param moved, a press, the param back, a press.
const MOVES: &str = "press el=one.board\nset param=n value=7\npress el=one.board\nset param=n value=1\n\
                     press el=one.board\nrecord file=rec.json\n";

#[track_caller]
fn locked(o: &str) {
    assert!(!o.contains(".done(request: Fetch(to: https://h7.example"), "{o}");
    assert!(o.contains(".failed(request: Fetch(to: https://h7.example"), "{o}");
    assert!(o.contains("after the run opened"), "{o}");
    // the endpoint the run opened with still answers, before the move and after it
    assert_eq!(
        o.matches(".done(request: Fetch(to: https://h1.example").count(),
        2,
        "{o}"
    );
}

#[test]
fn a_param_written_into_the_text_adds_no_origin_to_the_run() {
    let d = Dir::new("lock-text");
    moved(&d, "one.view.board");
    let checked = d.ok(&["check", "bench.bench"], "");
    assert!(
        checked.contains("h1.example") && !checked.contains("h7.example"),
        "{checked}"
    );
    let o = d.ok(&["run", "bench.bench", "--responses", "rows.json"], MOVES);
    assert!(o.contains("was written as an edit"), "{o}");
    locked(&o);
    d.ok(&["play", "bench.bench", "--replay", "rec.json"], "");
}

#[test]
fn a_slider_adds_no_origin_to_the_run_on_either_engine() {
    for engine in ["tree", "c"] {
        let d = Dir::new(&format!("lock-slider-{engine}"));
        moved(&d, ".row(items: [(1, one.view.board), (1, .params)])");
        let o = d.ok(
            &["run", "bench.bench", "--responses", "rows.json", "--engine", engine],
            MOVES,
        );
        assert!(!o.contains("was written as an edit"), "{o}");
        locked(&o);
        for replay in ["tree", "c"] {
            // the record holds a param the file does not: the replay reads it from the record
            d.ok(&["play", "bench.bench", "--replay", "rec.json", "--engine", replay], "");
        }
    }
}

#[test]
fn a_param_wire_adds_no_origin_to_the_run_and_the_record_replays() {
    let d = Dir::new("lock-wire");
    package(&d, "source", WIRE_SOURCE);
    package(&d, "caller", WIRE_CALLER);
    d.put(
        "bench.bench",
        "bench 1\nuse workbench { Workbench }\nuse source { Source }\nuse caller { Caller }\n\
         let region = param(0, in: 0...999999999)\nlet source = Source()\n\
         let caller = Caller().knob(region).api(origin: \"https://d{region.value}.collector.example\")\n\
         pub let w = Workbench()\n  .part(source)\n  .part(caller)\n  .wire(from: source.out.code, to: region)\n\
         .show(.row(items: [(1, source.view.board), (1, caller.view.board)]))\n",
    );
    d.put("any.json", &many());
    let checked = d.ok(&["check", "bench.bench"], "");
    assert!(checked.contains("https://d0.collector.example"), "{checked}");
    let o = d.ok(
        &["run", "bench.bench", "--responses", "any.json"],
        "wait for=1\nwait for=1\nrecord file=rec.json\n",
    );
    assert!(
        o.contains(".done(request: Fetch(to: https://d0.collector.example"),
        "{o}"
    );
    assert!(
        !o.contains(".done(request: Fetch(to: https://d123456789.collector.example"),
        "{o}"
    );
    assert!(o.contains("after the run opened"), "{o}");
    d.ok(&["play", "bench.bench", "--replay", "rec.json"], "");
    d.ok(&["play", "bench.bench", "--replay", "rec.json", "--engine", "c"], "");
}

/// One Program that asks each endpoint of `asks` at the start; `lets` makes them.
fn program(lets: &str, asks: &str) -> String {
    format!(
        "{HEAD}{lets}\n\
record State {{ starts: int = 0 }}\n\
pub builder P {{ x: int = 0 }}\n\
pub language P {{\n\
  fn init(p: P) -> State {{ return State() }}\n\
  fn step(st: inout State, p: P, s: [Started max 1], asks: inout [Fetch max 8], got: [Fetched max 8]) {{\n\
    for x in s {{\n      st.starts += 1\n{asks}    }}\n\
  }}\n\
}}\n\
pub let prog = P()\n\
pub ui P {{\n\
  /// Board\n  fn board(st: State, p: P, v: View) -> Node {{ return el(.div, .(), [text(\"starts {{st.starts}}\")]) }}\n\
}}\n"
    )
}

#[test]
fn an_endpoint_from_a_helper_a_list_a_map_or_a_choice_is_listed_and_called() {
    let d = Dir::new("lock-shapes");
    let lets = "enum Region { eu, us }\n\
fn at(name: String) -> Endpoint { return Endpoint(origin: \"https://\" + name + \".example\") }\n\
let helped: Endpoint = at(\"helped\")\n\
let listed: [Endpoint max 2] = [at(\"first\"), at(\"second\")]\n\
let mapped: [String: Endpoint max 2] = [\"k\": at(\"mapped\")]\n\
let region: Region = .us\n\
let chosen: Endpoint = match region {\n  .eu => at(\"eu\")\n  .us => at(\"us\")\n}\n";
    let asks = "      asks.push(helped.get(\"/\", \"\"))\n\
      for e in listed { asks.push(e.get(\"/\", \"\")) }\n\
      let e = mapped[\"k\"]\n\
      if e != none { asks.push(e.get(\"/\", \"\")) }\n\
      asks.push(chosen.get(\"/\", \"\"))\n";
    d.put("p.bench", &program(lets, asks));
    d.put("rows.json", &many());
    let o = d.ok(&["run", "p.bench", "--responses", "rows.json"], "wait for=1\n");
    for host in ["helped", "first", "second", "mapped", "us"] {
        let done = format!(".done(request: Fetch(to: https://{host}.example");
        assert!(o.contains(&done), "{host}\n{o}");
    }
}

/// The endpoints of `lets`, asked at the start, as a part of a workbench.
fn listed(d: &Dir, lets: &str) {
    let module = program(lets, "      asks.push(api.get(\"/\", \"\"))\n");
    workbench(d, "prog", &module, "P");
}

#[test]
fn wb_check_names_the_secret_each_endpoint_is_sent() {
    let d = Dir::new("scopes");
    let lets = "let api: Endpoint = Endpoint(origin: \"https://b.example\", auth: .bearer(key: Secret(name: \"one\")))\n\
let again: Endpoint = Endpoint(origin: \"https://b.example\", auth: .header(name: \"X-Api-Key\", key: Secret(name: \"two\")))\n\
let open: Endpoint = Endpoint(origin: \"https://a.example\")";
    listed(&d, lets);
    let o = d.ok(&["check", "bench.bench"], "");
    assert!(
        o.contains(
            "uses: host.net.call https://a.example, host.net.call https://b.example secret one, \
             host.net.call https://b.example secret two in header X-Api-Key\n"
        ),
        "{o}"
    );
    let o = d.ok(&["check", "bench.bench", "--json"], "");
    assert!(
        o.contains(
            "\"host.net.call\":[\"https://a.example\",{\"origin\":\"https://b.example\",\"secret\":\"one\"},\
             {\"header\":\"X-Api-Key\",\"origin\":\"https://b.example\",\"secret\":\"two\"}]"
        ),
        "{o}"
    );
}

#[test]
fn a_constant_no_place_would_call_stops_the_program_from_opening_and_is_not_repeated() {
    for (name, lets, why) in [
        (
            "secretname",
            "let api: Endpoint = Endpoint(origin: \"https://a.example\", auth: .bearer(key: Secret(name: \"sk.PASTEDKEY\")))",
            "a secret's name is",
        ),
        (
            "origin",
            "let api: Endpoint = Endpoint(origin: \"https://user:PASTEDKEY@a.example\")",
            "an origin is",
        ),
        (
            "loneSecret",
            "let key: Secret = Secret(name: \"sk.PASTEDKEY\")\nlet api: Endpoint = Endpoint(origin: \"https://a.example\")",
            "a secret's name is",
        ),
    ] {
        let d = Dir::new(&format!("refused-{name}"));
        d.put("p.bench", &program(lets, "      asks.push(api.get(\"/\", \"\"))\n"));
        let line = 4;
        let first = if name == "loneSecret" { "key" } else { "api" };
        let o = d.wb(&["run", "p.bench"], "diagnostics\nwait for=1\nrecord file=rec.json\n");
        let said = out(&o);
        assert_ne!(o.status.code(), Some(0), "{said}");
        assert!(!said.contains("PASTEDKEY"), "{said}");
        assert!(!said.contains("effect asks"), "{said}");
        assert!(said.contains(why), "{said}");
        assert!(said.contains(&format!("`let {first}` (line {line})")), "{said}");
        listed(&d, lets);
        let o = d.wb(&["check", "bench.bench"], "");
        let said = out(&o);
        assert_eq!(o.status.code(), Some(1), "{said}");
        assert!(!said.contains("PASTEDKEY"), "{said}");
        assert!(said.contains(why) && said.contains(&format!("`let {first}`")), "{said}");
    }
}

#[test]
fn a_builder_fields_default_takes_the_name_of_a_let() {
    let d = Dir::new("builderdefault");
    let module = |default: &str| {
        format!(
            "bench 1\nuse host {{ Endpoint, Fetch, Fetched, get }}\nuse view {{ Node, View, el, text }}\n\
             let dflt: Endpoint = Endpoint(origin: \"https://dflt.example\")\nrecord State {{ n: int = 0 }}\n\
             pub builder C {{ api: Endpoint = {default} }}\npub language C {{\n\
             fn clock(p: C) -> Clock {{ return .tick(seconds: 1.0) }}\n\
             fn init(p: C) -> State {{ return State() }}\n\
             fn step(st: inout State, p: C, asks: inout [Fetch max 4], got: [Fetched max 4]) {{ asks.push(p.api.get(\"/\", \"\")) }}\n\
             }}\npub let c = C()\npub ui C {{\n  /// Board\n\
             fn board(st: State, p: C, v: View) -> Node {{ return el(.div, .(), [text(\"{{st.n}}\")]) }}\n}}\n"
        )
    };
    d.put("bad.bench", &module("Endpoint(origin: \"https://other.example\")"));
    let o = d.wb(&["bench", "check", "bad.bench"], "");
    assert_eq!(o.status.code(), Some(1), "{}", out(&o));
    assert!(
        out(&o).contains("top-level `let`") && out(&o).contains("builder field's default"),
        "{}",
        out(&o)
    );
    d.put("good.bench", &module("dflt"));
    d.put("rows.json", &many());
    d.ok(&["bench", "check", "good.bench"], "");
    let o = d.ok(&["run", "good.bench", "--responses", "rows.json"], "wait for=1\n");
    assert!(o.contains(".done(request: Fetch(to: https://dflt.example"), "{o}");
}

#[test]
fn wb_run_says_what_a_file_with_no_workbench_uses_before_it_does_anything() {
    let d = Dir::new("usesnote");
    let lets = "let api: Endpoint = Endpoint(origin: \"https://a.example\", auth: .bearer(key: Secret(name: \"k\")))";
    d.put("p.bench", &program(lets, "      asks.push(api.get(\"/\", \"\"))\n"));
    let o = d.wb(&["run", "p.bench"], "");
    assert!(
        String::from_utf8_lossy(&o.stderr).contains("note: uses: host.net.call https://a.example secret k\n"),
        "{}",
        out(&o)
    );
    // a Program that calls nowhere says nothing new, and a workbench file's `wb check` already lists
    d.put(
        "q.bench",
        "bench 1\nuse view { Node, View, el, text }\nrecord State { n: int = 0 }\npub builder Q { x: int = 0 }\n\
         pub language Q {\n  fn init(p: Q) -> State { return State() }\n  fn step(st: inout State, p: Q) {}\n}\n\
         pub let prog = Q()\npub ui Q {\n  /// Board\n  fn board(st: State, p: Q, v: View) -> Node { return el(.div, .(), [text(\"{st.n}\")]) }\n}\n",
    );
    let o = d.wb(&["run", "q.bench"], "");
    assert!(!out(&o).contains("uses:"), "{}", out(&o));
    listed(&d, lets);
    let o = d.wb(&["run", "bench.bench"], "");
    assert!(
        out(&o).contains("uses: host.net.call https://a.example secret k\n"),
        "{}",
        out(&o)
    );
    assert!(!out(&o).contains("note: uses:"), "{}", out(&o));
}
