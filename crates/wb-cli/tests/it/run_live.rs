//! `wb run --live` (bench/HOST.md `[host.live]`), the binary against loopback servers of the test's own: never the real
//! network.

#[path = "../../../wb-live/tests/it/server.rs"]
mod server;

pub(crate) use server::Server;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::run_live_models::{ASKER, DOWN, chat, go as go_asks, live as live_models, model_server, usual};

const WB: &str = env!("CARGO_BIN_EXE_wb");

/// What each `control name=go kind=<n>` asks; `API` is the server's origin and `OTHER` one nobody listens on.
const PROGRAM: &str = r#"bench 1
use host { Endpoint, Fetch, Fetched, Secret, Save, Saved, WallTime, get, asText }
use view { Node, View, el, text }

let api: Endpoint = Endpoint(origin: "API", auth: .bearer(key: Secret(name: "a_key")))
let other: Endpoint = Endpoint(origin: "OTHER")

record Go { kind: int = 0 }
record State { said: String = "", at: i64 = 0, persist count: int = 0 }
pub builder Calls { x: int = 0 }
pub language Calls {
  fn init(p: Calls) -> State { return State() }
  fn step(st: inout State, p: Calls, go: [Go max 8], asks: inout [Fetch max 8], got: [Fetched max 8], files: inout [Save max 2], saved: [Saved max 2], w: WallTime = WallTime(epochMs: 0, offsetMinutes: 0)) {
    for g in go {
      st.count += 1
      st.at = w.epochMs
      if g.kind == 1 {
        asks.push(Fetch(to: api, method: .post, path: "/items", body: "item".utf8, tag: "post"))
      } else if g.kind == 2 {
        asks.push(api.get("/echo", "echo"))
      } else if g.kind == 3 {
        asks.push(api.get("/broken", "broken"))
      } else if g.kind == 4 {
        files.push(Save(name: "said.txt", media: "text/plain", bytes: st.said.utf8))
      } else if g.kind == 5 {
        asks.push(other.get("/there", "other"))
      } else {
        asks.push(api.get("/latest", "latest"))
      }
    }
    for a in got {
      st.said = st.said + match a {
        .done(request, response) => "|{request.tag} {response.status} " + (response.body.asText() ?? "?")
        .refused(request, why) => "|{request.tag} {why}"
        .failed(request, why) => "|{request.tag} {why}"
      }
    }
  }
  fn text(st: State, p: Calls) -> String { return "at={st.at} {st.said}" }
}
pub let calls = Calls()

pub ui Calls {
  /// Ask
  control go = .record
  /// Board
  fn board(st: State, p: Calls, v: View) -> Node { return el(.div, .(), [text(st.said)]) }
}
"#;

/// A Program that writes as it starts, with a value it keeps.
const AT_START: &str = r#"bench 1
use host { Endpoint, Fetch, Fetched, Started }
use view { Node, View, el, text }

let api: Endpoint = Endpoint(origin: "API")

record State { said: String = "", persist count: int = 0 }
pub builder Calls { x: int = 0 }
pub language Calls {
  fn init(p: Calls) -> State { return State() }
  fn step(st: inout State, p: Calls, s: [Started max 1], asks: inout [Fetch max 2], got: [Fetched max 2]) {
    for x in s {
      st.count += 1
      asks.push(Fetch(to: api, method: .post, path: "/items", tag: "start"))
    }
    for a in got {
      st.said = st.said + match a {
        .done(request, response) => "|{request.tag} {response.status}"
        .refused(request, why) => "|{request.tag} {why}"
        .failed(request, why) => "|{request.tag} {why}"
      }
    }
  }
  fn text(st: State, p: Calls) -> String { return st.said }
}
pub let calls = Calls()

pub ui Calls {
  /// Board
  fn board(st: State, p: Calls, v: View) -> Node { return el(.div, .(), [text(st.said)]) }
}
"#;

/// A port nobody listens on.
const OTHER: &str = "http://127.0.0.1:9";

const POLICY: &str = r#"{"allow": [{"request": "fetch", "to": "API", "method": "post", "path": "/items"}]}"#;

fn ok_body(s: &mut std::net::TcpStream, status: u16, headers: &str, body: &str) {
    let _ = write!(
        s,
        "HTTP/1.1 {status} X\r\n{headers}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
}

/// Answers by path; `/echo` gives back the request's `Authorization`, in a header and in the body.
pub(crate) struct Api {
    pub(crate) server: Server,
    /// What `--store`'s file held when each request had arrived.
    store_then: Arc<Mutex<Vec<String>>>,
}

fn api(store: PathBuf) -> Api {
    let store_then: Arc<Mutex<Vec<String>>> = Arc::default();
    let into = store_then.clone();
    let server = Server::reading(move |s, request| {
        into.lock()
            .expect("store")
            .push(std::fs::read_to_string(&store).unwrap_or_default());
        let auth = request
            .lines()
            .find_map(|l| l.strip_prefix("Authorization: "))
            .unwrap_or("")
            .to_string();
        match request.split(' ').nth(1).unwrap_or("") {
            "/echo" => ok_body(s, 200, &format!("X-Echo: {auth}\r\n"), &format!("you sent {auth}")),
            "/broken" => {
                let _ = s.write_all(b"HTTP/1.1 200 X\r\nContent-Length: 500\r\n\r\npart");
            }
            "/items" => ok_body(s, 201, "", "made"),
            _ => ok_body(s, 200, "", "rate"),
        }
    });
    Api { server, store_then }
}

pub(crate) struct Dir(pub(crate) PathBuf);

impl Dir {
    /// A folder with the Program, a policy that allows its write and settings that bind `a_key` to the server.
    pub(crate) fn new(name: &str) -> (Dir, Api) {
        let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("wb-run-live-{name}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");
        let api = api(dir.join("store.json"));
        let d = Dir(dir);
        let origin = api.server.origin();
        d.put("calls.bench", &PROGRAM.replace("API", &origin).replace("OTHER", OTHER));
        d.put("start.bench", &AT_START.replace("API", &origin));
        d.put("policy.json", &POLICY.replace("API", &origin));
        d.put("settings.json", &settings(&origin));
        (d, api)
    }

    pub(crate) fn put(&self, name: &str, text: &str) {
        std::fs::write(self.0.join(name), text).expect("write");
    }

    pub(crate) fn wb_env(&self, args: &[&str], script: &str, env: &[(&str, Option<&str>)]) -> Output {
        let mut c = Command::new(WB);
        c.args(args)
            .current_dir(&self.0)
            .env("WB_TEST_KEY", key())
            .env("XDG_CONFIG_HOME", self.0.join("config"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        for (name, value) in env {
            match value {
                Some(v) => c.env(name, v),
                None => c.env_remove(name),
            };
        }
        let mut child = c.spawn().expect("spawn wb");
        // a run refused before it reads its script closes the pipe
        let _ = child.stdin.take().expect("stdin").write_all(script.as_bytes());
        child.wait_with_output().expect("wait")
    }

    pub(crate) fn wb(&self, args: &[&str], script: &str) -> Output {
        self.wb_env(args, script, &[])
    }

    #[track_caller]
    pub(crate) fn ok(&self, args: &[&str], script: &str) -> String {
        let o = self.wb(args, script);
        assert_eq!(o.status.code(), Some(0), "{args:?}\n{}", out(&o));
        out(&o)
    }
}

pub(crate) fn out(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned() + &String::from_utf8_lossy(&o.stderr)
}

fn settings(origin: &str) -> String {
    format!(r#"{{"secrets": {{"a_key": {{"origin": "{origin}", "env": "WB_TEST_KEY"}}}}}}"#)
}

/// A value of this run's own, so that finding it means it leaked.
pub(crate) fn key() -> &'static str {
    static KEY: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    KEY.get_or_init(|| {
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH).expect("clock").as_nanos();
        format!("canary-{:x}-{nanos:x}", std::process::id())
    })
}

/// The arguments of a live run of `file` against `api`, then `more`.
pub(crate) fn live<'a>(origin: &'a str, file: &'a str, more: &[&'a str]) -> Vec<&'a str> {
    let mut a = vec!["run", file, "--live", origin, "--settings", "settings.json"];
    a.extend(more);
    a
}

pub(crate) fn go(kinds: &[u8]) -> String {
    kinds
        .iter()
        .map(|k| format!("control name=go kind={k}\n"))
        .collect::<String>()
        + "print\n"
}

fn requests(api: &Api) -> Vec<String> {
    api.server.all()
}

#[test]
fn a_live_fetch_is_performed_with_the_secret_and_the_write_a_policy_allows() {
    let (d, api) = Dir::new("performed");
    let origin = api.server.origin();
    let o = d.ok(
        &live(&origin, "calls.bench", &["--policy", "policy.json"]),
        &go(&[0, 1]),
    );
    assert!(o.contains("|latest 200 rate") && o.contains("|post 201 made"), "{o}");
    let sent = requests(&api);
    assert_eq!(sent.len(), 2, "{sent:?}");
    for r in &sent {
        assert!(r.contains(&format!("Authorization: Bearer {}\r\n", key())), "{r}");
    }
    assert!(
        sent[1].starts_with("POST /items HTTP/1.1\r\n") && sent[1].ends_with("\r\n\r\nitem"),
        "{}",
        sent[1]
    );
}

/// The files of `dir` and below that hold `value`.
fn holding(dir: &Path, value: &str) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(dir).expect("read") {
        let path = entry.expect("entry").path();
        if path.is_dir() {
            found.extend(holding(&path, value));
        } else {
            let mut bytes = Vec::new();
            std::fs::File::open(&path)
                .and_then(|mut f| f.read_to_end(&mut bytes))
                .expect("read");
            if bytes.windows(value.len()).any(|w| w == value.as_bytes()) {
                found.push(path);
            }
        }
    }
    found
}

#[test]
fn the_canary_is_in_nothing_the_run_makes_or_prints() {
    let (d, api) = Dir::new("canary");
    // the search finds a value planted on purpose, in a folder below
    std::fs::create_dir_all(d.0.join("out")).expect("mkdir");
    d.put("out/planted", &format!("x{}x", key()));
    assert_eq!(holding(&d.0, key()), [d.0.join("out/planted")]);
    std::fs::remove_file(d.0.join("out/planted")).expect("remove");

    let origin = api.server.origin();
    let script = go(&[0, 1, 2, 3, 4]) + "record file=rec.json\n";
    let flags = ["--policy", "policy.json", "--store", "store.json", "--out", "out"];
    let text = d.ok(&live(&origin, "calls.bench", &flags), &script);
    let json = d.ok(
        &live(&origin, "calls.bench", &[&flags[..], &["--json"]].concat()),
        &script,
    );
    // the echo and the failure happened, so the search looked past them
    for o in [&text, &json] {
        assert!(o.contains("|echo the response held the secret"), "{o}");
        assert!(o.contains("|broken the reply broke off"), "{o}");
        assert!(!o.contains(key()), "{o}");
    }
    assert_eq!(requests(&api).iter().filter(|r| r.contains(key())).count(), 8);
    // an ask, a fallback and an echo of a model's server, its own files searched with the rest
    let echo = Server::reading(|s, request| {
        let auth = request
            .lines()
            .find_map(|l| l.strip_prefix("Authorization: "))
            .unwrap_or("");
        ok_body(s, 200, "", &chat("m", &format!("you sent {auth}")));
    });
    let gone = model_server(404, format!(r#"{{"error": {{"message": "{}"}}}}"#, key()));
    let good = model_server(200, chat("m", "from the tier"));
    d.put("asker.bench", ASKER);
    for (name, preferred) in [
        ("echo", echo.origin()),
        ("gone", gone.origin()),
        ("down", DOWN.to_string()),
    ] {
        d.put("models.json", &usual(&preferred, &good.origin()));
        let record = go_asks(&[0, 1]) + &format!("record file={name}.json\n");
        let flags = ["--store", "store.json", "--out", "out"];
        let text = d.ok(&live_models("asker.bench", &flags), &record);
        let json = d.ok(
            &live_models("asker.bench", &[&flags[..], &["--json"]].concat()),
            &record,
        );
        for o in [&text, &json] {
            assert_eq!(
                o.contains("|ai the response held the secret"),
                name != "down",
                "{name}: {o}"
            );
            assert_eq!(
                o.contains("|ai tier balanced m from the tier"),
                name == "down",
                "{name}: {o}"
            );
            assert!(!o.contains(key()), "{name}: {o}");
        }
        assert!(d.0.join(format!("out/{name}.json")).exists(), "{name}");
    }
    let keyed = |s: &Server| s.all().iter().filter(|r| r.contains(key())).count();
    assert_eq!((keyed(&echo), keyed(&gone), keyed(&good)), (4, 4, 2));
    std::fs::write(d.0.join("core.wasm"), [0, 97, 115, 109, 1, 0, 0, 0]).expect("write");
    let bundled = d.ok(
        &["bundle", "calls.bench", "--wasm", "core.wasm", "--out", "bundled"],
        "",
    );
    assert!(!bundled.contains(key()), "{bundled}");
    for made in ["out/rec.json", "store.json", "out/said.txt", "bundled"] {
        assert!(d.0.join(made).exists(), "{made}");
    }
    assert_eq!(holding(&d.0, key()), [] as [PathBuf; 0]);
}

#[test]
fn a_write_needs_a_policy_row_and_is_told_which() {
    let (d, api) = Dir::new("policy");
    let origin = api.server.origin();
    let row = format!("{{\"request\": \"fetch\", \"to\": \"{origin}\", \"method\": \"post\", \"path\": \"/items\"}}");
    let o = d.ok(&live(&origin, "calls.bench", &[]), &go(&[1, 0]));
    assert!(o.contains("|post declined") && o.contains("|latest 200"), "{o}");
    assert!(o.contains(&row), "{o}");
    d.put("none.json", r#"{"allow": []}"#);
    let o = d.ok(&live(&origin, "calls.bench", &["--policy", "none.json"]), &go(&[1]));
    assert!(o.contains("|post declined") && o.contains(&row), "{o}");
    // a queued respond does not stand for the person
    let script = "respond to=asks outcome=done status=200\n".to_string() + &go(&[1]);
    let o = d.ok(&live(&origin, "calls.bench", &[]), &script);
    assert!(o.contains("|post declined"), "{o}");
    assert!(
        requests(&api).iter().all(|r| !r.starts_with("POST")),
        "{:?}",
        requests(&api)
    );
    // the row the note gives is one that allows it
    d.put("row.json", &format!("{{\"allow\": [{row}]}}"));
    let o = d.ok(&live(&origin, "calls.bench", &["--policy", "row.json"]), &go(&[1]));
    assert!(o.contains("|post 201"), "{o}");
}

#[test]
fn the_kept_values_are_in_the_file_before_a_write_leaves() {
    let (d, api) = Dir::new("stored-first");
    let origin = api.server.origin();
    let flags = ["--policy", "policy.json", "--store", "store.json"];
    d.ok(&live(&origin, "calls.bench", &flags), &go(&[1]));
    let then = api.store_then.lock().expect("store").clone();
    assert_eq!(then, ["{\"count\":1}\n"]);
}

#[test]
fn a_store_that_cannot_be_written_fails_a_write_unperformed() {
    let (d, api) = Dir::new("unwritable");
    let origin = api.server.origin();
    let flags = ["--policy", "policy.json", "--store", "no/folder/store.json"];
    let o = d.wb(&live(&origin, "calls.bench", &flags), &go(&[1, 0]));
    // the run fails for the store, as without `--live`
    assert_eq!(o.status.code(), Some(4), "{}", out(&o));
    let o = out(&o);
    assert!(o.contains("|post not performed") && o.contains("|latest 200"), "{o}");
    let sent = requests(&api);
    assert!(sent.len() == 1 && sent[0].starts_with("GET /latest "), "{sent:?}");
    // a write asked for as the run opens, too
    let o = d.wb(&live(&origin, "start.bench", &flags), "wait for=1\nprint\n");
    assert!(out(&o).contains("|start not performed"), "{}", out(&o));
    assert_eq!(requests(&api).len(), 1);
    let flags = ["--policy", "policy.json", "--store", "start.json"];
    let o = d.ok(&live(&origin, "start.bench", &flags), "wait for=1\nprint\n");
    assert!(o.contains("|start 201"), "{o}");
}

#[test]
fn an_origin_no_live_names_gets_no_request() {
    let (d, api) = Dir::new("not-named");
    let origin = api.server.origin();
    let (second, first) = (
        Server::answering(b"HTTP/1.1 200 X\r\nContent-Length: 0\r\n\r\n"),
        origin.clone(),
    );
    d.put(
        "two.bench",
        &PROGRAM.replace("API", &first).replace("OTHER", &second.origin()),
    );
    d.put(
        "rows.json",
        r#"[{"request": "fetch", "outcome": "done", "status": 299}]"#,
    );
    // only the first is named: the second is answered by a row, or refused
    let o = d.ok(&live(&origin, "two.bench", &["--responses", "rows.json"]), &go(&[5]));
    assert!(o.contains("|other 299"), "{o}");
    let o = d.ok(&live(&origin, "two.bench", &[]), &go(&[5]));
    assert!(o.contains("|other notOffered"), "{o}");
    assert_eq!((api.server.connections(), second.connections()), (0, 0));
    // both named: each gets its own, and the second no secret
    let both = second.origin();
    let o = d.ok(&live(&origin, "two.bench", &["--live", &both]), &go(&[5, 0]));
    assert!(o.contains("|other 200") && o.contains("|latest 200"), "{o}");
    assert!(!second.request().contains(key()));
}

#[test]
fn a_queued_respond_comes_before_the_network_and_the_network_before_a_row() {
    let (d, api) = Dir::new("order");
    let origin = api.server.origin();
    d.put(
        "rows.json",
        r#"[{"request": "fetch", "outcome": "done", "status": 299}]"#,
    );
    let script = "respond to=asks outcome=done status=298\n".to_string() + &go(&[0, 0]);
    let o = d.ok(&live(&origin, "calls.bench", &["--responses", "rows.json"]), &script);
    assert!(
        o.contains("|latest 298") && o.contains("|latest 200 rate") && !o.contains("299"),
        "{o}"
    );
    assert_eq!(api.server.connections(), 1);
}

#[test]
fn a_denied_net_wins_over_live() {
    let (d, api) = Dir::new("denied");
    let origin = api.server.origin();
    let flags = ["--deny", "host.net.call", "--policy", "policy.json"];
    let o = d.ok(&live(&origin, "calls.bench", &flags), &go(&[0, 1]));
    assert!(
        o.contains("|latest notOffered") && o.contains("|post notOffered"),
        "{o}"
    );
    assert_eq!(api.server.connections(), 0);
}

#[test]
fn a_recorded_live_run_replays_and_calls_nobody() {
    let (d, api) = Dir::new("replay");
    let origin = api.server.origin();
    let script = go(&[0, 1, 2]) + "record file=rec.json\n";
    let first = d.ok(&live(&origin, "calls.bench", &["--policy", "policy.json"]), &script);
    let sent = api.server.connections();
    assert_eq!(sent, 3);
    let again = d.ok(&["run", "calls.bench", "--responses", "rec.json"], &go(&[0, 1, 2]));
    let said = |o: &str| {
        o.lines()
            .find(|l| l.contains("|latest"))
            .map(|l| l[l.find('|').unwrap()..].to_string())
    };
    assert_eq!(said(&first), said(&again), "{again}");
    assert_eq!(api.server.connections(), sent);
}

#[test]
fn the_clock_of_a_live_run_starts_now_unless_told() {
    let (d, api) = Dir::new("clock");
    let origin = api.server.origin();
    let at = |o: &str| -> u64 {
        let from = o.rfind("at=").expect("at=") + 3;
        o[from..]
            .chars()
            .take_while(char::is_ascii_digit)
            .collect::<String>()
            .parse()
            .expect("ms")
    };
    let script = "control name=go kind=4\nexpect text=calls value=x\n";
    let now = || SystemTime::now().duration_since(UNIX_EPOCH).expect("clock").as_millis() as u64;
    let before = now();
    let o = out(&d.wb(&live(&origin, "calls.bench", &[]), script));
    assert!(at(&o) >= before && at(&o) <= now(), "{o}");
    let o = out(&d.wb(
        &live(&origin, "calls.bench", &["--now", "2030-01-01T00:00:00Z"]),
        script,
    ));
    // the step is a moment after the start
    assert!((1_893_456_000_000..1_893_456_001_000).contains(&at(&o)), "{o}");
}

#[test]
fn a_workbenchs_fetch_is_live_too_with_its_kept_values_stored_first() {
    let (d, api) = Dir::new("workbench");
    let origin = api.server.origin();
    let module = AT_START
        .replace("API", &origin)
        .replace("pub let calls = Calls()\n", "")
        .replace("pub builder", "export builder");
    let hash = wb_package::hash_bytes(module.as_bytes());
    std::fs::create_dir_all(d.0.join("packages/calls")).expect("mkdir");
    d.put("packages/calls/calls.bench", &module);
    d.put(
        "packages/calls/wb-package.json",
        &format!(
            "{{\"name\": \"calls\", \"version\": \"1.0.0\", \"modules\": [\"calls.bench\"], \"files\": {{\"calls.bench\": \"{hash}\"}}}}"
        ),
    );
    d.put(
        "bench.bench",
        "bench 1\nuse workbench { Workbench }\nuse calls { Calls }\nlet one = Calls()\n\
         pub let w = Workbench()\n  .part(one)\n  .show(one.view.board)\n",
    );
    let flags = ["--policy", "policy.json", "--store", "store.json"];
    let o = d.ok(&live(&origin, "bench.bench", &flags), "wait for=1\nprint\n");
    assert!(o.contains("|start 201"), "{o}");
    let then = api.store_then.lock().expect("store").clone();
    assert!(then.len() == 1 && then[0].contains("count"), "{then:?}");
}

/// Each refusal comes before anything runs: its exit code, what it says, and no connection.
#[test]
fn what_cannot_be_done_is_refused_before_anything_runs() {
    let (d, api) = Dir::new("refused");
    let origin = api.server.origin();
    let here = settings(&origin);
    let refused = |args: &[&str], env: &[(&str, Option<&str>)], code: i32, says: &[&str]| {
        let o = d.wb_env(args, &go(&[0]), env);
        let o_text = out(&o);
        assert_eq!(o.status.code(), Some(code), "{args:?} {env:?}: {o_text}");
        assert!(says.iter().all(|s| o_text.contains(s)), "{says:?}: {o_text}");
        assert!(!o_text.contains("> names") && !o_text.contains(key()), "{o_text}");
        assert_eq!(api.server.connections(), 0, "{args:?}");
    };
    let usual = live(&origin, "calls.bench", &[]);
    refused(
        &["run", "calls.bench", "--live", "https://nowhere.invalid"],
        &[],
        4,
        &["https://nowhere.invalid", &origin, OTHER],
    );
    refused(&["run", "calls.bench", "--live", "all"], &[], 2, &["--live", "origin"]);
    refused(&["run", "calls.bench", "--live"], &[], 2, &["--live"]);
    refused(
        &["run", "calls.bench", "--settings", "settings.json"],
        &[],
        2,
        &["--settings", "--live"],
    );
    // no settings at all, none for this secret, and one for another origin
    let bare = ["run", "calls.bench", "--live", &origin];
    refused(&bare, &[], 4, &["a_key", &origin]);
    refused(
        &live(&origin, "calls.bench", &["--settings", "gone.json"]),
        &[],
        4,
        &["gone.json"],
    );
    d.put("settings.json", &settings("https://elsewhere.example"));
    refused(&usual, &[], 4, &["a_key", &origin, "WB_TEST_KEY", "another origin"]);
    d.put("settings.json", r#"{"secrets": {}, "extra": 1}"#);
    refused(&usual, &[], 4, &["extra"]);
    d.put("settings.json", &here);
    for value in [None, Some(""), Some("short77")] {
        refused(&usual, &[("WB_TEST_KEY", value)], 4, &["a_key", &origin, "WB_TEST_KEY"]);
    }
    let empty = d.0.join("empty");
    std::fs::create_dir_all(&empty).expect("mkdir");
    refused(&usual, &[("PATH", empty.to_str())], 5, &["curl"]);
    // the default settings file serves, and the named one above
    std::fs::create_dir_all(d.0.join("config/wb")).expect("mkdir");
    d.put("config/wb/settings.json", &here);
    assert!(d.ok(&bare, &go(&[0])).contains("|latest 200"));
    assert!(d.ok(&usual, &go(&[0])).contains("|latest 200"));
}
