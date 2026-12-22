//! `wb run --live models` (bench/HOST.md `[host.live-models]`), the binary against loopback servers of the test's
//! own: never a provider, and never the real network.

use crate::run_live::{Dir, Server, key, out};
use std::io::Write;

/// Each `control name=go kind=<n>` asks one model; the board shows who answered and what.
pub(crate) const ASKER: &str = r#"bench 1
use host { Model, Ask, Answered, Limit }
use view { Node, View, el, text }

let ai: Model = Model(prefer: "local-m")
let private: Model = Model(prefer: "local-m", fallback: .refuse)
let quick: Model = Model(tier: .fast)
let once: Model = Model(prefer: "local-m", limit: Limit(perDay: 1))

record Go { kind: int = 0 }
record State { said: String = "" }
pub builder Asker { x: int = 0 }
pub language Asker {
  fn init(p: Asker) -> State { return State() }
  fn step(st: inout State, p: Asker, go: [Go max 8], asks: inout [Ask max 8], got: [Answered max 8]) {
    for g in go {
      if g.kind == 1 {
        asks.push(Ask(to: private, messages: [.(from: .user, text: "secret words")], tag: "private"))
      } else if g.kind == 2 {
        asks.push(Ask(to: quick, messages: [.(from: .user, text: "hi")], tag: "quick"))
      } else if g.kind == 3 {
        asks.push(Ask(to: once, messages: [.(from: .user, text: "hi")], tag: "once"))
      } else {
        asks.push(Ask(to: ai, system: "Be brief.", messages: [.(from: .user, text: "hi")], tag: "ai"))
      }
    }
    for a in got {
      st.said = st.said + match a {
        .done(request, answer) => "|{request.tag} {answer.by} {answer.tier} " + answer.model + " " + answer.text
        .refused(request, why) => "|{request.tag} {why}"
        .failed(request, why) => "|{request.tag} {why}"
      }
    }
  }
  fn text(st: State, p: Asker) -> String { return st.said }
}
pub let asker = Asker()

pub ui Asker {
  /// Ask
  control go = .record
  /// Board
  fn board(st: State, p: Asker, v: View) -> Node { return el(.div, .(), [text(st.said)]) }
}
"#;

/// `ASKER`, which also asks as it starts.
fn started() -> String {
    ASKER
        .replace("use host { Model,", "use host { Started, Model,")
        .replace("go: [Go max 8], asks", "go: [Go max 8], began: [Started max 1], asks")
        .replace(
            "    for g in go {",
            "    for b in began { asks.push(Ask(to: quick, messages: [.(from: .user, text: \"x\")], tag: \"start\")) }\n    for g in go {",
        )
}

/// Nobody listens here.
pub(crate) const DOWN: &str = "http://127.0.0.1:9";

fn respond(s: &mut std::net::TcpStream, status: u16, body: &str) {
    let _ = write!(
        s,
        "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
}

/// A server that answers every request with `status` and `body`.
pub(crate) fn model_server(status: u16, body: String) -> Server {
    Server::reading(move |s, _| respond(s, status, &body))
}

pub(crate) fn chat(model: &str, text: &str) -> String {
    format!(
        r#"{{"model": "{model}", "choices": [{{"message": {{"content": "{text}", "reasoning": "PONDERING"}}, "finish_reason": "stop"}}]}}"#
    )
}

fn messages(model: &str, text: &str) -> String {
    format!(
        r#"{{"model": "{model}", "content": [{{"type": "thinking", "thinking": "PONDERING"}}, {{"type": "text", "text": "{text}"}}], "stop_reason": "end_turn"}}"#
    )
}

fn not_found() -> String {
    r#"{"error": {"code": "model_not_found", "message": "PROVIDERS OWN SENTENCE"}}"#.to_string()
}

/// A row, with the secret that goes to `origin` where `secret` names one.
fn row(key: &str, api: &str, origin: &str, secret: Option<&str>) -> String {
    let secret = secret.map_or(String::new(), |s| format!(r#", "secret": "{s}""#));
    format!(r#""{key}": {{"api": "{api}", "url": "{origin}/v1", "model": "the-{key}"{secret}}}"#)
}

/// Settings of `rows`, with secrets `a_key` and `b_key` bound to the two origins.
pub(crate) fn settings(a: &str, b: &str, rows: &[String]) -> String {
    format!(
        r#"{{"secrets": {{"a_key": {{"origin": "{a}", "env": "WB_TEST_KEY"}}, "b_key": {{"origin": "{b}", "env": "WB_TEST_KEY"}}}}, "models": {{{}}}}}"#,
        rows.join(", ")
    )
}

/// The usual rows: the preferred model at `a`, the tiers' at `b`, both with a key.
pub(crate) fn usual(a: &str, b: &str) -> String {
    let rows = [
        row("local-m", "chat", a, Some("a_key")),
        row("balanced", "chat", b, Some("b_key")),
        row("fast", "messages", b, Some("b_key")),
    ];
    settings(a, b, &rows)
}

/// A folder with the Program and `settings`.
fn dir(name: &str, settings: &str) -> Dir {
    let (d, _) = Dir::new(&format!("models-{name}"));
    d.put("asker.bench", ASKER);
    d.put("models.json", settings);
    d
}

pub(crate) fn live<'a>(file: &'a str, more: &[&'a str]) -> Vec<&'a str> {
    let mut a = vec!["run", file, "--live", "models", "--settings", "models.json"];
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

/// The preferred model's server and the tiers'.
fn two(status: u16, body: String) -> (Server, Server) {
    (
        model_server(status, body),
        model_server(200, chat("tier-model", "from the tier")),
    )
}

#[test]
fn the_preferred_row_answers_and_the_answer_says_so() {
    let (a, b) = two(200, chat("local-model", "from the preferred"));
    let d = dir("preferred", &usual(&a.origin(), &b.origin()));
    let o = d.ok(&live("asker.bench", &[]), &go(&[0, 1]));
    assert!(
        o.contains("|ai preferred balanced local-model from the preferred"),
        "{o}"
    );
    assert!(
        o.contains("|private preferred balanced local-model from the preferred"),
        "{o}"
    );
    assert!(!o.contains("PONDERING"), "{o}");
    assert_eq!((a.connections(), b.connections()), (2, 0));
    let sent = a.all().join("");
    assert!(
        sent.contains("POST /v1/chat/completions HTTP/1.1") && sent.contains(r#""model":"the-local-m""#),
        "{sent}"
    );
    assert!(sent.contains(&format!("Authorization: Bearer {}\r\n", key())), "{sent}");
}

#[test]
fn nothing_sent_or_a_404_asks_the_tiers_row_and_says_so() {
    for (name, status, a_origin, why) in [
        ("down", 0, true, "the connection failed"),
        ("gone", 404, false, "a wrong `url`"),
    ] {
        let a = model_server(status, not_found());
        let b = model_server(200, chat("tier-model", "from the tier"));
        let preferred = if a_origin { DOWN.to_string() } else { a.origin() };
        let d = dir(name, &usual(&preferred, &b.origin()));
        let o = d.ok(&live("asker.bench", &[]), &go(&[0]));
        assert!(o.contains("|ai tier balanced tier-model from the tier"), "{o}");
        let note = o.lines().find(|l| l.contains("`local-m`") && l.contains(why));
        assert!(note.is_some_and(|l| l.contains("`balanced` was asked")), "{o}");
        assert!(!o.contains("PROVIDERS OWN SENTENCE"), "{o}");
        assert_eq!((a.connections(), b.connections()), (usize::from(!a_origin), 1));
    }
}

#[test]
fn a_program_that_does_not_open_is_not_said_to_lack_a_model_or_an_endpoint() {
    let d = dir("tier-word", &usual(DOWN, DOWN));
    d.put("asker.bench", &ASKER.replace("\"local-m\"", "\"fast\""));
    for args in [
        live("asker.bench", &[]),
        vec!["run", "asker.bench", "--live", "https://a.example"],
    ] {
        let o = d.wb(&args, &go(&[0]));
        let text = out(&o);
        assert_eq!(o.status.code(), Some(4), "{text}");
        assert!(text.contains("does not open") && text.contains("`wb check`"), "{text}");
        assert!(!text.contains("has no"), "{text}");
    }
}

#[test]
fn a_model_that_refuses_to_fall_back_asks_nobody_else() {
    let b = model_server(200, chat("tier-model", "from the tier"));
    let d = dir("refuse-down", &usual(DOWN, &b.origin()));
    let o = d.ok(&live("asker.bench", &[]), &go(&[1]));
    assert!(o.contains("|private the connection failed"), "{o}");
    assert_eq!(b.connections(), 0);
    let (a, b) = two(404, not_found());
    let d = dir("refuse-gone", &usual(&a.origin(), &b.origin()));
    let o = d.ok(&live("asker.bench", &[]), &go(&[1]));
    assert!(o.contains("|private the provider has no such model"), "{o}");
    assert_eq!((a.connections(), b.connections()), (1, 0));
}

#[test]
fn every_other_failure_is_the_asks_own_and_is_sent_once() {
    for (status, says) in [
        (401, "refused the key"),
        (429, "limited"),
        (500, "status 500"),
        (200, "200 with an error"),
    ] {
        let (a, b) = two(status, not_found().replace("model_not_found", "server_error"));
        let d = dir(&format!("status-{status}"), &usual(&a.origin(), &b.origin()));
        let o = d.ok(&live("asker.bench", &[]), &go(&[0]));
        assert!(o.contains("|ai ") && o.contains(says), "{o}");
        assert!(!o.contains("PROVIDERS OWN SENTENCE"), "{o}");
        assert_eq!((a.connections(), b.connections()), (1, 0), "{status}");
    }
}

#[test]
fn every_request_counts_toward_the_most_the_fallbacks_too() {
    let (a, b) = two(404, not_found());
    let d = dir("most", &usual(&a.origin(), &b.origin()));
    let o = d.ok(&live("asker.bench", &["--live-most", "1"]), &go(&[0]));
    assert!(o.contains("|ai limited") && o.contains("at most 1 live request"), "{o}");
    assert!(!o.contains("was asked"), "{o}");
    assert_eq!((a.connections(), b.connections()), (1, 0));
    // the model's own limit counts the ask once, whatever it took
    let (a, b) = two(404, not_found());
    let d = dir("limit", &usual(&a.origin(), &b.origin()));
    let o = d.ok(&live("asker.bench", &[]), &go(&[3, 3]));
    assert!(o.contains("|once tier") && o.contains("|once limited"), "{o}");
    assert_eq!((a.connections(), b.connections()), (1, 1));
}

#[test]
fn a_respond_comes_first_and_no_row_of_a_response_file_is_reached() {
    let (a, b) = two(200, chat("local-model", "from the server"));
    let d = dir("order", &usual(&a.origin(), &b.origin()));
    d.put(
        "rows.json",
        r#"[{"request": "ask", "outcome": "done", "text": "from the file"}]"#,
    );
    let script = "respond to=asks outcome=done text=\"from respond\"\n".to_string() + &go(&[0, 0]);
    let o = d.ok(&live("asker.bench", &["--responses", "rows.json"]), &script);
    assert!(
        o.contains("from respond") && o.contains("from the server") && !o.contains("from the file"),
        "{o}"
    );
    assert_eq!(a.connections(), 1);
}

#[test]
fn a_replay_a_deny_and_a_run_without_the_flag_ask_nobody() {
    let (a, b) = two(200, chat("local-model", "from the server"));
    let d = dir("nobody", &usual(&a.origin(), &b.origin()));
    let o = d.ok(&live("asker.bench", &[]), &(go(&[0]) + "record file=rec.json\n"));
    assert_eq!(a.connections(), 1);
    let again = d.ok(&["run", "asker.bench", "--responses", "rec.json"], &go(&[0]));
    let said = |o: &str| o.lines().find_map(|l| l.find("|ai ").map(|at| l[at..].to_string()));
    assert!(said(&o).is_some_and(|s| s.contains("from the server")), "{o}");
    assert_eq!(said(&o), said(&again), "{again}");
    let o = d.ok(&["run", "asker.bench"], &go(&[0]));
    assert!(o.contains("|ai notOffered"), "{o}");
    let o = d.ok(&live("asker.bench", &["--deny", "host.model"]), &go(&[0, 1]));
    assert!(o.contains("|ai notOffered") && o.contains("|private notOffered"), "{o}");
    // a deny needs no row: nothing would be asked
    d.put("models.json", "{}");
    d.ok(&live("asker.bench", &["--deny", "host.model"]), &go(&[0]));
    assert_eq!((a.connections(), b.connections()), (1, 0));
}

#[test]
fn a_failed_script_line_stops_the_asks_and_the_opening_waits_for_a_respond() {
    let (a, b) = two(200, chat("local-model", "from the server"));
    let d = dir("script", &usual(&a.origin(), &b.origin()));
    d.put("started.bench", &started());
    // what the opening asked waits for the first line, which fails here
    let o = out(&d.wb(&live("started.bench", &[]), "respond to=nope outcome=done\nprint\n"));
    assert!(o.contains("nothing is sent") && o.contains("|start notOffered"), "{o}");
    assert_eq!((a.connections(), b.connections()), (0, 0));
    let script = "respond to=asks outcome=done text=\"queued\"\nwait for=1\nprint\n";
    let o = d.ok(&live("started.bench", &[]), script);
    assert!(o.contains("|start tier fast  queued"), "{o}");
    assert_eq!((a.connections(), b.connections()), (0, 0));
}

#[test]
fn a_workbenchs_ask_is_live_too() {
    let a = model_server(200, chat("local-model", "unasked"));
    let b = model_server(200, messages("tier-model", "from the server"));
    let d = dir("workbench", &usual(&a.origin(), &b.origin()));
    let module = started()
        .replace("pub let asker = Asker()\n", "")
        .replace("pub builder", "export builder");
    let hash = wb_package::hash_bytes(module.as_bytes());
    std::fs::create_dir_all(d.0.join("packages/asker")).expect("mkdir");
    d.put("packages/asker/asker.bench", &module);
    d.put(
        "packages/asker/wb-package.json",
        &format!(
            "{{\"name\": \"asker\", \"version\": \"1.0.0\", \"modules\": [\"asker.bench\"], \"files\": {{\"asker.bench\": \"{hash}\"}}}}"
        ),
    );
    d.put(
        "bench.bench",
        "bench 1\nuse workbench { Workbench }\nuse asker { Asker }\nlet one = Asker()\n\
         pub let w = Workbench()\n  .part(one)\n  .show(one.view.board)\n",
    );
    let o = d.ok(&live("bench.bench", &[]), "wait for=1\nprint\n");
    assert!(o.contains("|start tier fast tier-model from the server"), "{o}");
    assert_eq!((a.connections(), b.connections()), (0, 1));
}

#[test]
fn what_cannot_be_asked_is_refused_before_anything_runs() {
    let (a, b) = two(200, chat("local-model", "x"));
    let (a_at, b_at) = (a.origin(), b.origin());
    let d = dir("refused", "{}");
    let refused = |args: &[&str], env: &[(&str, Option<&str>)], code: i32, says: &[&str]| {
        let o = d.wb_env(args, &go(&[0]), env);
        let text = out(&o);
        assert_eq!(o.status.code(), Some(code), "{args:?}: {text}");
        assert!(says.iter().all(|s| text.contains(s)), "{says:?}: {text}");
        assert!(!text.contains("> names") && !text.contains(key()), "{text}");
        assert_eq!((a.connections(), b.connections()), (0, 0), "{args:?}");
    };
    let usual_args = live("asker.bench", &[]);
    let local = row("local-m", "chat", &a_at, Some("a_key"));
    let balanced = row("balanced", "chat", &b_at, None);
    let fast = row("fast", "chat", &b_at, None);
    // no row at all, then each Model that has none, with the row to add
    refused(&usual_args, &[], 4, &["balanced", r#""api": "<chat or messages>""#]);
    d.put(
        "models.json",
        &settings(&a_at, &b_at, &[balanced.clone(), local.clone()]),
    );
    refused(&usual_args, &[], 4, &["host.model fast", r#""fast""#]);
    d.put(
        "models.json",
        &settings(&a_at, &b_at, &[balanced.clone(), fast.clone()]),
    );
    refused(&usual_args, &[], 4, &["local-m only", r#""local-m""#]);
    // a search, a Program with no model, settings that do not read
    d.put(
        "search.bench",
        &ASKER.replace("Model(tier: .fast)", "Model(tier: .fast, search: true)"),
    );
    d.put("models.json", &usual(&a_at, &b_at));
    refused(&live("search.bench", &[]), &[], 4, &["search"]);
    refused(&live("calls.bench", &[]), &[], 4, &["no `Model`"]);
    refused(
        &live("asker.bench", &["--settings", "gone.json"]),
        &[],
        4,
        &["gone.json"],
    );
    d.put("models.json", r#"{"models": {"fast": {"api": "grpc"}}}"#);
    refused(&usual_args, &[], 4, &["`fast`", "`chat` or `messages`"]);
    // a secret that does not bind: another origin, and a variable that holds nothing
    d.put(
        "models.json",
        &settings(
            "https://elsewhere.example",
            &b_at,
            &[local.clone(), balanced.clone(), fast.clone()],
        ),
    );
    refused(&usual_args, &[], 4, &["`local-m`", "a_key", &a_at]);
    d.put("models.json", &settings(&a_at, &b_at, &[local, balanced, fast]));
    refused(&usual_args, &[("WB_TEST_KEY", None)], 4, &["`local-m`", "WB_TEST_KEY"]);
    // flags that go with `--live`, and the word itself
    refused(&["run", "asker.bench", "--live-most", "3"], &[], 2, &["--live-most"]);
    refused(
        &["run", "asker.bench", "--live", "model"],
        &[],
        2,
        &["--live", "models"],
    );
}

#[test]
fn a_missing_preferred_row_starts_with_a_note_and_only_reachable_secrets_are_asked_for() {
    let (a, b) = two(200, chat("local-model", "x"));
    let (a_at, b_at) = (a.origin(), b.origin());
    let rows = [
        row("balanced", "chat", &b_at, None),
        row("fast", "chat", &b_at, None),
        // no Model reaches these, so their secrets are not asked for
        row("best", "chat", &a_at, Some("nothing")),
        row("unused", "chat", &a_at, Some("a_key")),
    ];
    let d = dir("missing", &settings(&a_at, &b_at, &rows));
    let program = ASKER.replace(
        r#"let private: Model = Model(prefer: "local-m", fallback: .refuse)"#,
        "let private: Model = Model()",
    );
    d.put("asker.bench", &program);
    let o = d.wb_env(&live("asker.bench", &[]), &go(&[0]), &[("WB_TEST_KEY", None)]);
    let text = out(&o);
    assert_eq!(o.status.code(), Some(0), "{text}");
    assert!(
        text.lines()
            .any(|l| l.starts_with("note:") && l.contains("`local-m`") && l.contains("`balanced`")),
        "{text}"
    );
    assert!(text.contains("|ai tier balanced tier-model from the tier"), "{text}");
}

/// Both formats and no model at all, from one text.
#[test]
fn one_program_text_is_answered_by_a_chat_server_a_messages_server_and_a_file() {
    let d = dir("one-text", "{}");
    let rows = |api: &str, origin: &str| {
        let rows = [
            row("local-m", api, origin, None),
            row("fast", api, origin, None),
            row("balanced", api, origin, None),
        ];
        settings(origin, "https://b.example", &rows)
    };
    for (api, body) in [
        ("chat", chat("m-1", "<think>PONDERING</think>one answer")),
        ("messages", messages("m-1", "one answer")),
    ] {
        let server = model_server(200, body);
        d.put("models.json", &rows(api, &server.origin()));
        let o = d.ok(&live("asker.bench", &[]), &go(&[0]));
        assert!(
            o.contains("|ai preferred balanced m-1 one answer") && !o.contains("PONDERING"),
            "{api}: {o}"
        );
        assert_eq!(server.connections(), 1, "{api}");
    }
    d.put(
        "rows.json",
        r#"[{"request": "ask", "outcome": "done", "text": "one answer", "model": "m-1"}]"#,
    );
    let o = d.ok(&["run", "asker.bench", "--responses", "rows.json"], &go(&[0]));
    assert!(o.contains("|ai preferred balanced m-1 one answer"), "{o}");
    assert_eq!(std::fs::read_to_string(d.0.join("asker.bench")).expect("read"), ASKER);
}
