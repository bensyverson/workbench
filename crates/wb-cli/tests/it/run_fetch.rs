//! Calls out, headless (bench/HOST.md `[host.fetch]`, `[host.headless]`, `[host.responses]`, `[host.started]`): a
//! `Fetch` is refused unless `respond` or a response file answers it, the record replays on both engines and is a
//! response file itself, and a secret is a name everywhere. Every case runs the binary on temp folders.

use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use wb_package::hash_bytes;

pub(crate) const WB: &str = env!("CARGO_BIN_EXE_wb");

/// The value a place would attach for the secret `rates_key`: no output may hold it.
const SECRET_VALUE: &str = "zz-SECRET-VALUE-5f1c";

/// A currency converter. `kind` picks the request: a GET, a POST, or one a place must not perform.
const RATES: &str = r#"bench 1
use host { Endpoint, Fetch, Fetched, Secret, get, asText }
use view { Node, View, el, text }

let api: Endpoint = Endpoint(origin: "https://rates.example", auth: .bearer(key: Secret(name: "rates_key")))

record Go { code: String = "eur", kind: int = 0 }
record State { said: String = "", asked: String = "", persist count: int = 0 }
pub builder Rates { x: int = 0 }
pub language Rates {
  fn init(p: Rates) -> State { return State() }
  fn step(st: inout State, p: Rates, go: [Go max 100], asks: inout [Fetch max 100], got: [Fetched max 100]) {
    for g in go {
      st.count += 1
      if g.kind == 1 {
        asks.push(Fetch(to: api, method: .post, path: "/convert/" + g.code, query: [.(name: "to", value: g.code)], body: "code={g.code}".utf8, tag: "post"))
      } else if g.kind == 2 {
        asks.push(api.get("//evil.example/" + g.code, "bad"))
      } else if g.kind == 3 {
        asks.push(Fetch(to: api, path: "/", headers: [.(name: "accept", value: "a\r\nHost: evil.example")], tag: "bad"))
      } else if g.kind == 4 {
        for i in 0 ..< 70 { asks.push(api.get("/n/{i}", "many")) }
      } else {
        asks.push(api.get("/latest/" + g.code, "rate"))
      }
    }
    for a in got {
      st.said = match a {
        .done(request, response) => "done {response.status} " + (response.body.asText() ?? "?")
        .refused(request, why) => "refused {why}"
        .failed(request, why) => "failed " + why
      }
      st.asked = st.asked + "|" + st.said
    }
  }
  fn text(st: State, p: Rates) -> String { return st.said }
}
pub let rates = Rates()

pub ui Rates {
  /// Ask
  control go = .record
  /// Board
  fn board(st: State, p: Rates, v: View) -> Node { return el(.div, .(), [text(st.said)]) }
}
"#;

/// A watcher that takes its first step with no person.
const WATCH: &str = r#"bench 1
use host { Endpoint, Fetch, Fetched, Started, get }
use view { Node, View, el, text }

let status: Endpoint = Endpoint(origin: "https://status.example")

record State { code: int = 0, starts: int = 0, answers: int = 0, persist seen: int = 0, seenAtStart: int = 0 }
pub builder Watch { x: int = 0 }
pub language Watch {
  fn init(p: Watch) -> State { return State() }
  fn step(st: inout State, p: Watch, s: [Started max 1], asks: inout [Fetch max 1], got: [Fetched max 4]) {
    for x in s {
      st.starts += 1
      st.seenAtStart = st.seen
      st.seen += 1
      asks.push(status.get("/", "poll"))
    }
    for a in got {
      st.answers += 1
      match a {
        .done(request, response) => st.code = response.status
        .refused(request, why) => {}
        .failed(request, why) => {}
      }
    }
  }
  fn text(st: State, p: Watch) -> String { return "starts {st.starts} answers {st.answers} code {st.code} at-start {st.seenAtStart}" }
}
pub let watch = Watch()

pub ui Watch {
  /// Board
  fn board(st: State, p: Watch, v: View) -> Node { return el(.div, .(), [text("code {st.code} starts {st.starts}")]) }
}
"#;

/// A Program that keeps an endpoint, so a person's store file can hold one the Program never made.
const KEEPS: &str = r#"bench 1
use host { Endpoint, Fetch, Fetched, get, Secret }
use view { Node, View, el, text }

let api: Endpoint = Endpoint(origin: "https://rates.example", auth: .bearer(key: Secret(name: "rates_key")))

record Go { n: int = 0 }
record State { said: String = "", persist to: [Endpoint max 1] = [] }
pub builder Keeps { x: int = 0 }
pub language Keeps {
  fn init(p: Keeps) -> State { return State() }
  fn step(st: inout State, p: Keeps, go: [Go max 4], asks: inout [Fetch max 4], got: [Fetched max 4]) {
    for g in go {
      if st.to.count == 0 { st.to.push(api) }
      for e in st.to { asks.push(e.get("/x", "")) }
    }
    for a in got {
      st.said = match a {
        .done(request, response) => "done {response.status}"
        .refused(request, why) => "refused {why}"
        .failed(request, why) => "failed " + why
      }
    }
  }
  fn text(st: State, p: Keeps) -> String { return st.said }
}
pub let keeps = Keeps()

pub ui Keeps {
  /// Ask
  control go = .record
  /// Board
  fn board(st: State, p: Keeps, v: View) -> Node { return el(.div, .(), [text(st.said)]) }
}
"#;

const RESPONSES: &str = r#"[
  {"request": "fetch", "to": "https://rates.example", "path": "/latest/eur", "outcome": "done", "status": 200,
   "headers": {"Content-Type": "text/plain", "Set-Cookie": "s=1"}, "body": "eur.txt"},
  {"request": "fetch", "path": "/latest/gbp", "tag": "rate", "outcome": "refused", "why": "declined"},
  {"request": "fetch", "method": "get", "path": "/latest/jpy", "outcome": "failed", "why": "no route"},
  {"request": "fetch", "method": "post", "path": "/convert/chf", "outcome": "done", "status": 404}
]"#;

const THREE: &str = "control name=go code=eur\nexpect text=rates value=\"done 200 1.07\"\n\
control name=go code=gbp\nexpect text=rates value=\"refused declined\"\n\
control name=go code=jpy\nexpect text=rates value=\"failed no route\"\n";

pub(crate) struct Dir(PathBuf);

impl Dir {
    pub(crate) fn new(name: &str) -> Dir {
        let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("wb-run-fetch-{name}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");
        let d = Dir(dir);
        d.put("rates.bench", RATES);
        d.put("watch.bench", WATCH);
        d.put("keeps.bench", KEEPS);
        d.put("answers.json", RESPONSES);
        d.put("eur.txt", "1.07");
        d
    }

    pub(crate) fn put(&self, name: &str, text: &str) {
        let path = self.0.join(name);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
        std::fs::write(path, text).expect("write");
    }

    pub(crate) fn read(&self, name: &str) -> String {
        std::fs::read_to_string(self.0.join(name)).expect("read")
    }

    pub(crate) fn wb(&self, args: &[&str], script: &str) -> Output {
        let mut child = Command::new(WB)
            .args(args)
            .current_dir(&self.0)
            .env("WB_SECRET_RATES_KEY", SECRET_VALUE)
            .env("WB_SECRET_rates_key", SECRET_VALUE)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn wb");
        child
            .stdin
            .take()
            .expect("stdin")
            .write_all(script.as_bytes())
            .expect("write script");
        child.wait_with_output().expect("wait")
    }

    #[track_caller]
    pub(crate) fn ok(&self, args: &[&str], script: &str) -> String {
        let o = self.wb(args, script);
        assert_eq!(o.status.code(), Some(0), "{args:?}\n{}", out(&o));
        out(&o)
    }
}

pub(crate) fn out(o: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    )
}

/// The package `name` of one module, and a workbench file showing its `builder`.
pub(crate) fn workbench(d: &Dir, name: &str, module: &str, builder: &str) {
    let module = module
        .replace(&format!("pub let {name} = {builder}()\n"), "")
        .replace("pub builder", "export builder");
    package(d, name, &module);
    d.put(
        "bench.bench",
        &format!(
            "bench 1\nuse workbench {{ Workbench }}\nuse {name} {{ {builder} }}\nlet one = {builder}()\n\
             pub let w = Workbench()\n  .part(one)\n  .show(one.view.board)\n"
        ),
    );
}

#[test]
fn wb_check_prints_the_origin_a_fetch_may_reach() {
    let d = Dir::new("check");
    workbench(&d, "rates", RATES, "Rates");
    let o = d.ok(&["check", "bench.bench"], "");
    assert!(
        o.contains("uses: host.store, host.net.call https://rates.example secret rates_key\n"),
        "{o}"
    );
    let o = d.ok(&["check", "bench.bench", "--json"], "");
    assert!(
        o.contains("\"host.net.call\":[{\"origin\":\"https://rates.example\",\"secret\":\"rates_key\"}]"),
        "{o}"
    );
}

#[test]
fn wb_check_refuses_an_endpoint_that_is_no_origin() {
    let d = Dir::new("badorigin");
    let bad = RATES.replace("https://rates.example\"", "https://rates.example/v1\"");
    workbench(&d, "rates", &bad, "Rates");
    let o = d.wb(&["check", "bench.bench"], "");
    assert_eq!(o.status.code(), Some(1), "{}", out(&o));
    assert!(out(&o).contains("an origin is"), "{}", out(&o));
}

#[test]
fn with_no_answer_a_fetch_is_refused() {
    let d = Dir::new("refused");
    let o = d.ok(
        &["run", "rates.bench"],
        "control name=go code=eur\nexpect text=rates value=\"refused notOffered\"\n",
    );
    assert!(
        o.contains("effect asks Fetch(to: https://rates.example, method: .get, path: \"/latest/eur\""),
        "{o}"
    );
}

#[test]
fn a_response_file_answers_done_refused_and_failed_and_the_record_replays_on_both_engines() {
    let d = Dir::new("replay");
    let script = format!(
        "{THREE}control name=go code=chf kind=1\nexpect text=rates value=\"done 404 \"\nrecord file=rec.json\n"
    );
    d.ok(&["run", "rates.bench", "--responses", "answers.json"], &script);
    let rec = d.read("rec.json");
    assert!(!rec.contains("set-cookie") && !rec.contains("s=1"), "{rec}");
    assert!(rec.contains("content-type"), "{rec}");
    d.ok(&["bench", "play", "rates.bench", "--replay", "rec.json"], "");
    d.ok(
        &["bench", "play", "rates.bench", "--replay", "rec.json", "--engine", "c"],
        "",
    );
    // the C engine makes a record the tree replays
    d.ok(
        &["run", "rates.bench", "--responses", "answers.json", "--engine", "c"],
        &script.replace("rec.json", "c.json"),
    );
    d.ok(&["bench", "play", "rates.bench", "--replay", "c.json"], "");
}

#[test]
fn a_record_is_a_response_file_for_a_later_run() {
    let d = Dir::new("asfile");
    d.ok(
        &["run", "rates.bench", "--responses", "answers.json"],
        &format!("{THREE}record file=rec.json\n"),
    );
    // in another order: each request gets the outcome the record holds for an equal one
    d.ok(
        &["run", "rates.bench", "--responses", "rec.json"],
        "control name=go code=jpy\nexpect text=rates value=\"failed no route\"\n\
         control name=go code=eur\nexpect text=rates value=\"done 200 1.07\"\n",
    );
    let o = d.wb(
        &["run", "rates.bench", "--responses", "rec.json"],
        "control name=go code=usd\n",
    );
    assert_eq!(o.status.code(), Some(1), "{}", out(&o));
}

#[test]
fn a_request_no_row_matches_is_refused_listed_and_fails_the_run() {
    let d = Dir::new("unmatched");
    let o = d.wb(
        &["run", "rates.bench", "--responses", "answers.json"],
        "control name=go code=usd\nexpect text=rates value=\"refused notOffered\"\n",
    );
    assert_eq!(o.status.code(), Some(1), "{}", out(&o));
    assert!(out(&o).contains("no row of the response file"), "{}", out(&o));
    assert!(out(&o).contains("/latest/usd"), "{}", out(&o));
    // a row is used once
    let o = d.wb(
        &["run", "rates.bench", "--responses", "answers.json"],
        "control name=go code=eur\ncontrol name=go code=eur\nexpect text=rates value=\"refused notOffered\"\n",
    );
    assert_eq!(o.status.code(), Some(1), "{}", out(&o));
}

#[test]
fn a_response_file_that_does_not_read_is_refused_before_anything_runs() {
    let d = Dir::new("badfile");
    for bad in [
        r#"{"request": "fetch"}"#,
        r#"[{"request": "fetch", "outcome": "done"}]"#,
        r#"[{"request": "fetch", "outcome": "done", "status": 200, "boddy": "eur.txt"}]"#,
        r#"[{"request": "fetch", "outcome": "done", "status": 200, "body": "absent.txt"}]"#,
        r#"[{"request": "fetch", "outcome": "refused", "why": "no"}]"#,
        r#"[{"request": "fetch", "outcome": "done", "status": 99}]"#,
        r#"[{"request": "ask", "outcome": "done", "status": 200}]"#,
    ] {
        d.put("bad.json", bad);
        let o = d.wb(&["run", "rates.bench", "--responses", "bad.json"], "control name=go\n");
        assert_eq!(o.status.code(), Some(4), "{bad}\n{}", out(&o));
        assert!(!out(&o).contains("effect asks"), "{bad}\n{}", out(&o));
    }
}

#[test]
fn respond_answers_the_next_fetch_on_a_port() {
    let d = Dir::new("respond");
    d.ok(
        &["run", "rates.bench"],
        "respond to=asks outcome=done status=201 body=eur.txt\ncontrol name=go\nexpect text=rates value=\"done 201 1.07\"\n\
         respond to=asks outcome=failed why=\"timed out\"\ncontrol name=go\nexpect text=rates value=\"failed timed out\"\n\
         respond to=asks outcome=refused why=tooLarge\ncontrol name=go\nexpect text=rates value=\"refused tooLarge\"\n\
         respond to=asks outcome=done\ncontrol name=go\nexpect text=rates value=\"done 200 \"\n",
    );
    let o = d.wb(
        &["run", "rates.bench"],
        "respond to=asks outcome=failed why=x status=200\n",
    );
    assert_ne!(o.status.code(), Some(0), "{}", out(&o));
}

#[test]
fn a_request_that_could_leave_the_endpoint_fails_and_is_not_answered_by_a_row() {
    let d = Dir::new("tricks");
    d.put(
        "any.json",
        r#"[{"request": "fetch", "outcome": "done", "status": 200}]"#,
    );
    for kind in [2, 3] {
        let o = d.wb(
            &["run", "rates.bench", "--responses", "any.json"],
            &format!("control name=go kind={kind}\nexpect text=rates has=\"failed \"\n"),
        );
        assert_eq!(o.status.code(), Some(0), "{}", out(&o));
    }
}

#[test]
fn an_endpoint_the_program_never_made_is_not_called() {
    let d = Dir::new("tamper");
    let ask = "control name=go\nexpect text=keeps value=\"done 200\"\n";
    d.put(
        "any.json",
        r#"[{"request": "fetch", "outcome": "done", "status": 200}]"#,
    );
    d.ok(
        &["run", "keeps.bench", "--responses", "any.json", "--store", "s.json"],
        ask,
    );
    let store = d.read("s.json");
    assert!(store.contains("https://rates.example"), "{store}");
    // the person's own store keeps working, and a changed origin does not
    d.ok(
        &["run", "keeps.bench", "--responses", "any.json", "--store", "s.json"],
        ask,
    );
    d.put("s.json", &store.replace("rates.example", "evil.example"));
    d.ok(
        &["run", "keeps.bench", "--responses", "any.json", "--store", "s.json"],
        "control name=go\nexpect text=keeps has=\"failed \"\n",
    );
}

#[test]
fn a_secret_is_its_name_in_the_record_the_output_and_a_bundle() {
    let d = Dir::new("secret");
    let mut all = d.ok(
        &["run", "rates.bench", "--responses", "answers.json", "--json"],
        &format!("{THREE}print\nrecord file=rec.json\n"),
    );
    all += &d.ok(&["run", "rates.bench", "--responses", "answers.json"], THREE);
    let rec = d.read("rec.json");
    assert!(rec.contains("rates_key"), "the record names the secret: {rec}");
    assert!(all.contains("rates_key"), "the output names the secret: {all}");
    all += &rec;
    workbench(&d, "rates", RATES, "Rates");
    // the page's own core is not under test: any module's header stands in for it
    std::fs::write(d.0.join("core.wasm"), b"\0asm\x01\0\0\0").expect("write");
    all += &d.ok(
        &["bundle", "bench.bench", "--out", "page.html", "--wasm", "core.wasm"],
        "",
    );
    all += &d.read("page.html");
    assert!(!all.contains(SECRET_VALUE));
}

#[test]
fn started_arrives_once_with_the_kept_values_already_there() {
    let d = Dir::new("started");
    d.put(
        "any.json",
        r#"[{"request": "fetch", "outcome": "done", "status": 204}]"#,
    );
    let script = "wait for=1\nwait for=1\nexpect text=watch value=\"starts 1 answers 1 code 204 at-start 0\"\nrecord file=rec.json\n";
    d.ok(
        &["run", "watch.bench", "--responses", "any.json", "--store", "s.json"],
        script,
    );
    d.ok(&["bench", "play", "watch.bench", "--replay", "rec.json"], "");
    d.ok(
        &["bench", "play", "watch.bench", "--replay", "rec.json", "--engine", "c"],
        "",
    );
    d.ok(
        &["run", "watch.bench", "--responses", "any.json", "--store", "s.json"],
        &script.replace("at-start 0", "at-start 1"),
    );
}

#[test]
fn respond_answers_the_fetch_of_a_runs_first_instant() {
    let d = Dir::new("first");
    d.ok(
        &["run", "watch.bench"],
        "respond to=asks outcome=done status=202\nexpect text=watch has=\"code 202\"\n",
    );
}

#[test]
fn a_workbench_part_is_started_and_answered_and_its_record_replays() {
    let d = Dir::new("part");
    workbench(&d, "watch", WATCH, "Watch");
    d.put(
        "any.json",
        r#"[{"request": "fetch", "outcome": "done", "status": 204}]"#,
    );
    d.ok(
        &["run", "bench.bench", "--responses", "any.json"],
        "wait for=1\nexpect text=one has=\"code 204\"\nrecord file=rec.json\n",
    );
    d.ok(&["play", "bench.bench", "--replay", "rec.json"], "");
    d.ok(&["play", "bench.bench", "--replay", "rec.json", "--engine", "c"], "");
}

#[test]
fn the_kept_values_are_written_before_a_request_that_writes_is_performed() {
    let d = Dir::new("kept-first");
    let o = d.ok(
        &["run", "rates.bench", "--responses", "answers.json", "--store", "s.json"],
        "control name=go code=chf kind=1\n",
    );
    let store = o.find("store count").expect("a store row");
    let answer = o.find(".done(request: Fetch(").expect("an input row");
    assert!(store < answer, "{o}");
}

#[test]
fn a_denied_capability_refuses_whatever_the_file_answers() {
    let d = Dir::new("deny");
    let o = d.wb(
        &[
            "run",
            "rates.bench",
            "--responses",
            "answers.json",
            "--deny",
            "host.net.call",
        ],
        "control name=go\nexpect text=rates value=\"refused notOffered\"\n",
    );
    assert_eq!(o.status.code(), Some(0), "{}", out(&o));
}

#[test]
fn every_request_gets_one_outcome_past_the_most_one_command_answers() {
    let d = Dir::new("many");
    let o = d.ok(
        &["run", "rates.bench"],
        "control name=go kind=4\nwait for=1\nwait for=1\n",
    );
    assert_eq!(o.matches("input got .refused(").count(), 70, "{o}");
}

/// The package `name` of one module.
pub(crate) fn package(d: &Dir, name: &str, module: &str) {
    let file = format!("{name}.bench");
    d.put(&format!("packages/{name}/{file}"), module);
    d.put(
        &format!("packages/{name}/wb-package.json"),
        &format!(
            "{{\"name\": \"{name}\", \"version\": \"1.0.0\", \"modules\": [\"{file}\"], \"files\": {{\"{file}\": \"{}\"}}}}",
            hash_bytes(module.as_bytes())
        ),
    );
}

/// A part that keeps a count and posts once, at its start.
const PAYS: &str = r#"bench 1
use host { Endpoint, Fetch, Fetched, Started }
use view { Node, View, el, text }

let api: Endpoint = Endpoint(origin: "https://pay.example")

record State { persist sent: int = 0, said: String = "none" }
pub builder Pays { x: int = 0 }
pub language Pays {
  fn init(p: Pays) -> State { return State() }
  fn step(st: inout State, p: Pays, s: [Started max 1], asks: inout [Fetch max 4], got: [Fetched max 4]) {
    for x in s {
      st.sent += 1
      asks.push(Fetch(to: api, method: .post, path: "/pay", tag: "pay"))
    }
    for a in got {
      match a {
        .done(request, response) => st.said = "paid"
        .refused(request, why) => st.said = "refused"
        .failed(request, why) => st.said = why
      }
    }
  }
  fn text(st: State, p: Pays) -> String { return st.said }
}
pub let pays = Pays()

pub ui Pays {
  /// Board
  fn board(st: State, p: Pays, v: View) -> Node { return el(.div, .(), [text(st.said)]) }
}
"#;

#[test]
fn a_workbench_part_s_write_is_performed_once_its_store_holds_the_values() {
    let d = Dir::new("pays");
    d.put("pays.bench", PAYS);
    workbench(&d, "pays", PAYS, "Pays");
    d.put(
        "any.json",
        r#"[{"request": "fetch", "outcome": "done", "status": 200}]"#,
    );
    let o = d.ok(
        &["run", "bench.bench", "--responses", "any.json", "--store", "s.json"],
        "expect text=one has=paid\n",
    );
    assert!(o.contains("1 ok"), "{o}");
    assert!(d.read("s.json").contains("sent"), "{}", d.read("s.json"));
}
