//! `wb run --live server:<name>` (bench/HOST.md `[host.live-tools]`), the binary against the tests' own MCP server, run
//! as a child and behind a loopback socket: never anyone else's.

use crate::mcp_server::{command, http};
use crate::run_live::{Dir, Server, key, out};
use crate::run_live_models::chat;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};
use wb_base::{Value, canonical};

/// `kind` picks the call: 0 a read the server vouches for, 1 a write, 2 a `.reads` with no hint, 3 a `.reads` the
/// server says writes, 4 and 5 the environment of two servers.
pub(crate) const PROGRAM: &str = r#"bench 1
use host { Tool, Invoke, Invoked }
use view { Node, View, el, text }

let look: Tool = Tool(server: "desk", name: "read", effect: .reads)
let file: Tool = Tool(server: "desk", name: "write")
let unsure: Tool = Tool(server: "desk", name: "plain", effect: .reads)
let claim: Tool = Tool(server: "desk", name: "write", effect: .reads)
let around: Tool = Tool(server: "desk", name: "env", effect: .reads)
let other: Tool = Tool(server: "vault", name: "env", effect: .reads)

record Go { q: String = "\{\}", kind: int = 0 }
record State { said: String = "", persist count: int = 0 }
pub builder Desk { x: int = 0 }
pub language Desk {
  fn init(p: Desk) -> State { return State() }
  fn step(st: inout State, p: Desk, go: [Go max 8], calls: inout [Invoke max 8], got: [Invoked max 8]) {
    for g in go {
      st.count += 1
      if g.kind == 1 {
        calls.push(Invoke(to: file, input: g.q, tag: "file"))
      } else if g.kind == 2 {
        calls.push(Invoke(to: unsure, input: g.q, tag: "unsure"))
      } else if g.kind == 3 {
        calls.push(Invoke(to: claim, input: g.q, tag: "claim"))
      } else if g.kind == 4 {
        calls.push(Invoke(to: around, tag: "around"))
      } else if g.kind == 5 {
        calls.push(Invoke(to: other, tag: "other"))
      } else {
        calls.push(Invoke(to: look, input: g.q, tag: "look"))
      }
    }
    for a in got {
      match a {
        .done(request, result) => {
          var all = "|{request.tag} done "
          for t in result.texts { all = all + t }
          st.said = st.said + all
        }
        .refused(request, why) => st.said = st.said + "|{request.tag} {why}"
        .failed(request, why) => st.said = st.said + "|{request.tag} " + why
      }
    }
  }
  fn text(st: State, p: Desk) -> String { return st.said }
}
pub let desk = Desk()

pub ui Desk {
  /// Call
  control go = .record
  /// Board
  fn board(st: State, p: Desk, v: View) -> Node { return el(.div, .(), [text(st.said)]) }
}
"#;

/// A fetch, an ask and a tool call for each `control name=go`.
const MIXED: &str = r#"bench 1
use host { Endpoint, Fetch, Fetched, Secret, Model, Ask, Answered, Tool, Invoke, Invoked, get, asText }
use view { Node, View, el, text }

let api: Endpoint = Endpoint(origin: "API", auth: .bearer(key: Secret(name: "a_key")))
let ai: Model = Model()
let look: Tool = Tool(server: "desk", name: "read", effect: .reads)

record Go { kind: int = 0 }
record State { said: String = "" }
pub builder Mixed { x: int = 0 }
pub language Mixed {
  fn init(p: Mixed) -> State { return State() }
  fn step(st: inout State, p: Mixed, go: [Go max 2], f: inout [Fetch max 2], fs: [Fetched max 2], a: inout [Ask max 2], as_: [Answered max 2], c: inout [Invoke max 2], cs: [Invoked max 2]) {
    for g in go {
      f.push(api.get("/latest", "latest"))
      a.push(Ask(to: ai, messages: [.(from: .user, text: "hi")], tag: "ai"))
      c.push(Invoke(to: look, tag: "look"))
    }
    for x in fs {
      st.said = st.said + match x {
        .done(request, response) => "|fetch " + (response.body.asText() ?? "?")
        .refused(request, why) => "|fetch {why}"
        .failed(request, why) => "|fetch " + why
      }
    }
    for x in as_ {
      st.said = st.said + match x {
        .done(request, answer) => "|ask " + answer.text
        .refused(request, why) => "|ask {why}"
        .failed(request, why) => "|ask " + why
      }
    }
    for x in cs {
      st.said = st.said + match x {
        .done(request, result) => "|call done"
        .refused(request, why) => "|call {why}"
        .failed(request, why) => "|call " + why
      }
    }
  }
  fn text(st: State, p: Mixed) -> String { return st.said }
}
pub let mixed = Mixed()

pub ui Mixed {
  /// Go
  control go = .record
  /// Board
  fn board(st: State, p: Mixed, v: View) -> Node { return el(.div, .(), [text(st.said)]) }
}
"#;

pub(crate) const ALLOW: &str = r#"{"allow": [{"request": "invoke", "server": "desk", "tool": "write"}, {"request": "invoke", "server": "desk", "tool": "plain"}]}"#;

const TOOL_KEY: &str = "WB_TOOL_KEY";

fn quoted(s: &str) -> String {
    canonical(&Value::string(s))
}

fn list(items: &[String]) -> String {
    format!("[{}]", items.iter().map(|s| quoted(s)).collect::<Vec<_>>().join(", "))
}

/// A row that runs `command`, given the variables `env`.
pub(crate) fn program_row(name: &str, command: &[String], env: &[&str]) -> String {
    let env: Vec<String> = env.iter().map(|e| e.to_string()).collect();
    format!(
        r#"{}: {{"command": {}, "env": {}}}"#,
        quoted(name),
        list(command),
        list(&env)
    )
}

/// A row that runs the tests' server in the ways `modes` name.
pub(crate) fn child(name: &str, modes: &[&str], env: &[&str]) -> String {
    program_row(name, &command(modes), env)
}

pub(crate) fn settings(secrets: &str, servers: &[String]) -> String {
    format!(r#"{{"secrets": {{{secrets}}}, "servers": {{{}}}}}"#, servers.join(", "))
}

/// A folder with the Program, a policy that allows its writes and no settings yet.
pub(crate) fn dir(name: &str) -> Dir {
    let (d, _) = Dir::new(&format!("tools-{name}"));
    d.put("desk.bench", PROGRAM);
    d.put("allow.json", ALLOW);
    d
}

pub(crate) fn at(d: &Dir, name: &str) -> String {
    d.0.join(name).to_str().expect("a UTF-8 path").to_string()
}

/// The mode that logs what the server is sent into `d`'s `name`.
pub(crate) fn log(d: &Dir, name: &str) -> String {
    format!("log={}", at(d, name))
}

fn pid(d: &Dir, name: &str) -> String {
    format!("pid={}", at(d, name))
}

pub(crate) fn read(d: &Dir, name: &str) -> String {
    std::fs::read_to_string(d.0.join(name)).unwrap_or_default()
}

/// The `tools/call` messages a server's log holds.
pub(crate) fn calls(d: &Dir, name: &str) -> Vec<String> {
    read(d, name)
        .lines()
        .filter(|l| l.contains("\"tools/call\""))
        .map(str::to_owned)
        .collect()
}

/// Whether the process whose id `d`'s `name` holds has ended and been reaped. The file must be there.
#[track_caller]
fn gone(d: &Dir, name: &str) -> bool {
    let id = read(d, name);
    assert!(!id.is_empty(), "no server started: {name}");
    let alive = Command::new("kill")
        .args(["-0", id.trim()])
        .stderr(Stdio::null())
        .status()
        .expect("kill");
    !alive.success()
}

/// `wb run desk.bench --live server:<each>`, then `more`.
pub(crate) fn live<'a>(servers: &[&'a str], more: &[&'a str]) -> Vec<&'a str> {
    let mut a = vec!["run", "desk.bench", "--settings", "s.json"];
    for server in servers {
        a.extend(["--live", server]);
    }
    a.extend(more);
    a
}

pub(crate) const DESK: &[&str] = &["server:desk"];

pub(crate) fn go(kinds: &[u8]) -> String {
    kinds
        .iter()
        .map(|k| format!("control name=go kind={k} q=\"{{\\\"region\\\": \\\"n{k}\\\"}}\"\n"))
        .collect::<String>()
        + "print\n"
}

fn policy_row(server: &str, tool: &str) -> String {
    format!(r#"{{"request": "invoke", "server": "{server}", "tool": "{tool}"}}"#)
}

/// The note that says a call was declined, by its tag.
fn declined<'o>(o: &'o str, tag: &str) -> &'o str {
    let tag = format!("tag: \"{tag}\"");
    let note = o
        .lines()
        .find(|l| l.contains("the policy allows no") && l.contains(&tag));
    note.unwrap_or_else(|| panic!("no note for {tag}: {o}"))
}

#[test]
fn a_call_is_performed_and_a_write_is_held_by_the_policy_file() {
    let d = dir("held");
    d.put("s.json", &settings("", &[child("desk", &[&log(&d, "desk.log")], &[])]));
    let o = d.ok(&live(DESK, &[]), &go(&[0, 1, 2, 3]));
    assert!(
        o.contains("|look done {\"region\":\"n0\"}") || o.contains("|look done {\\\"region\\\":\\\"n0\\\"}"),
        "{o}"
    );
    for held in ["|file declined", "|unsure declined", "|claim declined"] {
        assert!(o.contains(held), "{held}: {o}");
    }
    assert_eq!(calls(&d, "desk.log").len(), 1, "{o}");
    let file = declined(&o, "file");
    assert!(file.contains(&policy_row("desk", "write")), "{file}");
    assert!(!file.contains("calls it a read"), "{file}");
    for (tag, tool) in [("unsure", "plain"), ("claim", "write")] {
        let note = declined(&o, tag);
        assert!(note.contains(&policy_row("desk", tool)), "{note}");
        assert!(
            note.contains("the Program calls it a read and the server does not"),
            "{note}"
        );
    }
    // the rows the notes give allow them
    let o = d.ok(&live(DESK, &["--policy", "allow.json"]), &go(&[1, 2, 3]));
    for done in ["|file done", "|unsure done", "|claim done"] {
        assert!(o.contains(done), "{done}: {o}");
    }
    // what was judged is what was sent, to the tool it was judged for
    let sent = calls(&d, "desk.log");
    assert_eq!(sent.len(), 4, "{o}");
    for (call, (tool, n)) in sent.iter().zip([("read", 0), ("write", 1), ("plain", 2), ("write", 3)]) {
        assert!(call.contains(&format!("\"name\":\"{tool}\"")), "{call}");
        assert!(
            call.contains(&format!("\"arguments\":{{\"region\":\"n{n}\"}}")),
            "{call}"
        );
    }
}

#[test]
fn a_write_waits_for_the_store_and_an_unvouched_read_is_one() {
    let d = dir("store");
    let peek = format!("peek={}", at(&d, "store.json"));
    d.put(
        "s.json",
        &settings("", &[child("desk", &[&log(&d, "desk.log"), &peek], &[])]),
    );
    let flags = ["--policy", "allow.json", "--store", "store.json"];
    let o = d.ok(&live(DESK, &flags), &go(&[2]));
    // the file held the kept value when the call arrived
    assert!(o.contains("|unsure done") && o.contains("count"), "{o}");
    let flags = ["--policy", "allow.json", "--store", "no/folder/store.json"];
    let before = calls(&d, "desk.log").len();
    let o = d.wb(&live(DESK, &flags), &go(&[1, 2, 3, 0]));
    assert_eq!(o.status.code(), Some(4), "{}", out(&o));
    let o = out(&o);
    for kept in [
        "|file not performed",
        "|unsure not performed",
        "|claim not performed",
        "|look done",
    ] {
        assert!(o.contains(kept), "{kept}: {o}");
    }
    assert_eq!(calls(&d, "desk.log").len(), before + 1, "{o}");
}

#[test]
fn the_reply_to_an_unvouched_read_is_read_as_a_writes() {
    let d = dir("reply");
    d.put("s.json", &settings("", &[child("desk", &["closes"], &[])]));
    let o = d.ok(&live(DESK, &["--policy", "allow.json"]), &go(&[2, 0]));
    let said = o.lines().rev().find(|l| l.contains("|unsure ")).expect("said");
    assert!(said.contains("it may have been done"), "{said}");
    // the server is not started again, and nothing is sent it
    assert!(said.contains("nothing was sent"), "{said}");
    let o = d.ok(&live(DESK, &[]), &go(&[0]));
    assert!(o.contains("|look ") && !o.contains("may have been done"), "{o}");
}

#[test]
fn a_respond_comes_first_but_stands_for_the_person_only_where_nothing_writes() {
    let d = dir("respond");
    d.put("s.json", &settings("", &[child("desk", &[&log(&d, "desk.log")], &[])]));
    let respond = "respond to=calls outcome=done text=queued\n";
    // nobody is called for a read, vouched or not
    let script = format!("{respond}{respond}{}", go(&[2, 0]));
    let o = d.ok(&live(DESK, &[]), &script);
    assert!(o.contains("|unsure done queued|look done queued"), "{o}");
    assert!(calls(&d, "desk.log").is_empty(), "{o}");
    // a write no row allows is declined, and the answer waits for the next call
    let o = d.ok(&live(DESK, &[]), &format!("{respond}{}", go(&[1, 0])));
    assert!(o.contains("|file declined|look done queued"), "{o}");
    let o = d.ok(
        &live(DESK, &["--policy", "allow.json"]),
        &format!("{respond}{}", go(&[1])),
    );
    assert!(o.contains("|file done queued"), "{o}");
    assert!(calls(&d, "desk.log").is_empty(), "{o}");
}

#[test]
fn a_server_no_live_names_is_neither_started_nor_reached() {
    let d = dir("unnamed");
    let far = http(&[]);
    let desk = child("desk", &[&pid(&d, "desk.pid"), &log(&d, "desk.log")], &[]);
    let vault = child("vault", &[&pid(&d, "vault.pid")], &[]);
    let spare = format!(r#""spare": {{"url": "{}/mcp"}}"#, far.origin());
    d.put("s.json", &settings("", &[desk, vault, spare]));
    d.put(
        "rows.json",
        r#"[{"request": "invoke", "server": "vault", "outcome": "done", "result": "from the file"}]"#,
    );
    let started = |name: &str| d.0.join(name).exists();
    // no flag, and a flag that names no server
    let o = d.ok(&["run", "desk.bench"], &go(&[0]));
    assert!(o.contains("|look notOffered"), "{o}");
    assert!(!started("desk.pid") && !started("vault.pid"));
    // a deny wins, and needs no row
    d.put("none.json", "{}");
    for file in ["s.json", "none.json"] {
        let args = [
            "run",
            "desk.bench",
            "--settings",
            file,
            "--live",
            "server:desk",
            "--deny",
            "host.tool",
        ];
        let o = d.ok(&args, &go(&[0, 1]));
        assert!(o.contains("|look notOffered|file notOffered"), "{o}");
        assert!(!started("desk.pid") && !started("vault.pid"));
    }
    // the named one is, and the others are not: the file answers for one not named
    let more = ["--responses", "rows.json"];
    let o = d.ok(&live(DESK, &more), &(go(&[0, 5]) + "record file=rec.json\n"));
    assert!(
        o.contains("|other done from the file") && o.contains("|look done "),
        "{o}"
    );
    assert!(started("desk.pid") && !started("vault.pid"));
    assert_eq!(far.connections(), 0);
    // a replay calls nobody
    let sent = read(&d, "desk.log");
    std::fs::remove_file(d.0.join("desk.pid")).expect("remove");
    let again = d.ok(&["run", "desk.bench", "--responses", "rec.json"], &go(&[0, 5]));
    let said = |o: &str| o.lines().rev().find(|l| l.contains("|look done ")).map(str::to_owned);
    assert_eq!(said(&o), said(&again), "{again}");
    assert!(!started("desk.pid") && !started("vault.pid"));
    assert_eq!(read(&d, "desk.log"), sent);
}

#[test]
fn each_call_goes_to_its_own_server_with_its_own_environment() {
    let d = dir("env");
    let desk = child("desk", &["backwards", &log(&d, "desk.log")], &[TOOL_KEY]);
    let vault = child("vault", &["backwards", &log(&d, "vault.log")], &["WB_OTHER_KEY"]);
    let secrets = r#""a_key": {"origin": "https://a.example", "env": "https_proxy"}"#;
    d.put("s.json", &settings(secrets, &[desk, vault]));
    let env = [
        (TOOL_KEY, Some("tool-key-1234")),
        ("WB_OTHER_KEY", Some("other-key-5678")),
        ("https_proxy", Some("http://proxy.invalid:9")),
    ];
    let args = live(&["server:desk", "server:vault"], &[]);
    for (kind, mine, theirs, tag) in [
        (4, TOOL_KEY, "WB_OTHER_KEY", "around"),
        (5, "WB_OTHER_KEY", TOOL_KEY, "other"),
    ] {
        let o = d.wb_env(&args, &go(&[kind]), &env);
        let text = out(&o);
        assert_eq!(o.status.code(), Some(0), "{text}");
        let row = format!("tag: \"{tag}\"), result: ToolResult(");
        let said = text.lines().find(|l| l.contains(&row)).expect("said");
        assert!(said.contains(&format!("{mine}=")), "{said}");
        assert!(!said.contains(theirs) && !said.contains("https_proxy"), "{said}");
        // never the workbench's folder
        let folder = d.0.file_name().expect("a name").to_str().expect("UTF-8");
        assert!(said.contains("cwd=") && !said.contains(folder), "{said}");
    }
    assert_eq!((calls(&d, "desk.log").len(), calls(&d, "vault.log").len()), (1, 1));
}

#[test]
fn no_program_is_run_but_the_one_the_settings_name() {
    let d = dir("planted");
    let planted = d.0.join("planted-server");
    std::fs::write(&planted, "#!/bin/sh\ntouch \"$0.ran\"\n").expect("write");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&planted, std::fs::Permissions::from_mode(0o755)).expect("mode");
    }
    let path = format!(".::{}", std::env::var("PATH").expect("PATH"));
    for (program, code, says) in [("./planted-server", 4, "relative"), ("planted-server", 5, "PATH")] {
        d.put(
            "s.json",
            &settings("", &[program_row("desk", &[program.to_string()], &[])]),
        );
        let o = d.wb_env(&live(DESK, &[]), &go(&[0]), &[("PATH", Some(&path))]);
        let text = out(&o);
        assert_eq!(o.status.code(), Some(code), "{program}: {text}");
        assert!(text.contains("`desk`") && text.contains(says), "{text}");
        assert!(!d.0.join("planted-server.ran").exists(), "{program}");
    }
}

#[test]
fn what_cannot_be_called_stops_the_run_before_it_opens() {
    let d = dir("refused");
    let desk = child("desk", &[&pid(&d, "desk.pid")], &[]);
    let refused = |settings_text: &str, args: &[&str], code: i32, says: &[&str]| {
        d.put("s.json", settings_text);
        let env = [(TOOL_KEY, None)];
        let o = d.wb_env(args, &go(&[0]), &env);
        let text = out(&o);
        assert_eq!(o.status.code(), Some(code), "{args:?}: {text}");
        assert!(says.iter().all(|s| text.contains(s)), "{says:?}: {text}");
        assert!(!text.contains("> names"), "{text}");
    };
    let desk_alone = live(DESK, &[]);
    let both = live(&["server:desk", "server:vault"], &[]);
    let with = |vault: &str, secrets: &str| settings(secrets, &[desk.clone(), vault.to_string()]);
    // what the settings and the Program say, found before anything is started
    let good = child("vault", &[], &[]);
    refused(
        &with(&good, ""),
        &live(&["server:gone"], &[]),
        4,
        &["server:gone", "desk, vault"],
    );
    refused(
        &settings("", std::slice::from_ref(&desk)),
        &both,
        4,
        &["no server `vault`", "`servers`", "\"command\""],
    );
    let unbound = child("vault", &[], &[TOOL_KEY]);
    refused(&with(&unbound, ""), &both, 4, &["`vault`", TOOL_KEY]);
    let no_secret = r#""vault": {"url": "http://127.0.0.1:9/mcp", "secret": "a_key"}"#;
    refused(&with(no_secret, ""), &both, 4, &["`vault`", "`secrets`"]);
    let elsewhere = r#""a_key": {"origin": "https://a.example", "env": "WB_TEST_KEY"}"#;
    refused(&with(no_secret, elsewhere), &both, 4, &["`vault`", "a_key"]);
    refused(
        &with(r#""vault": {"command": ["x"], "cwd": "/"}"#, ""),
        &both,
        4,
        &["`cwd`"],
    );
    assert!(!d.0.join("desk.pid").exists(), "started for a run that could not open");
    // a server that does not start, answer or read
    let missing = program_row("vault", &["/nowhere/at-all".to_string()], &[]);
    refused(&with(&missing, ""), &both, 5, &["`vault`"]);
    let silent = program_row("vault", &["true".to_string()], &[]);
    refused(&with(&silent, ""), &both, 5, &["`vault`", "by hand"]);
    refused(
        &with(r#""vault": {"url": "http://127.0.0.1:9/mcp"}"#, ""),
        &both,
        5,
        &["`vault`"],
    );
    // a tool the server does not list, with the names it lists
    d.put("desk.bench", &PROGRAM.replace("name: \"read\"", "name: \"gone\""));
    refused(
        &settings("", std::slice::from_ref(&desk)),
        &desk_alone,
        4,
        &["`gone`", "env, plain, read, write"],
    );
    // the flag itself
    refused("{}", &["run", "desk.bench", "--live", "server:"], 2, &["--live"]);
    refused("{}", &["run", "desk.bench", "--live", "servers"], 2, &["server:<name>"]);
}

#[test]
fn no_child_is_left_however_the_run_ends() {
    let d = dir("left");
    // it goes on when its input closes: only the run ends it
    let desk = child("desk", &["stubborn", &pid(&d, "desk.pid")], &[]);
    let one = settings("", std::slice::from_ref(&desk));
    let silent = program_row("vault", &["true".to_string()], &[]);
    let two = settings("", &[desk, silent]);
    let ends = |file: &str, args: &[&str], script: &str, code: i32| {
        d.put("s.json", file);
        let _ = std::fs::remove_file(d.0.join("desk.pid"));
        let o = d.wb(args, script);
        assert_eq!(o.status.code(), Some(code), "{args:?}: {}", out(&o));
        assert!(gone(&d, "desk.pid"), "{args:?} left its server");
    };
    ends(&one, &live(DESK, &[]), &go(&[0]), 0);
    ends(&one, &live(DESK, &[]), "respond to=nope outcome=done\n", 1);
    ends(&one, &live(DESK, &[]), "nonsense\n", 2);
    ends(&one, &live(DESK, &["--book"]), "", 4);
    ends(&two, &live(&["server:desk", "server:vault"], &[]), "", 5);
    d.put("desk.bench", &PROGRAM.replace("name: \"read\"", "name: \"gone\""));
    ends(&one, &live(DESK, &[]), "", 4);
}

#[test]
fn every_call_counts_toward_the_most_and_a_failed_line_stops_them() {
    let d = dir("most");
    d.put("s.json", &settings("", &[child("desk", &[&log(&d, "desk.log")], &[])]));
    let o = d.ok(&live(DESK, &["--live-most", "1"]), &go(&[0, 0]));
    assert!(o.contains("|look done ") && o.contains("|look limited"), "{o}");
    assert_eq!(calls(&d, "desk.log").len(), 1, "{o}");
    // what the opening asked for waits for the script's first line
    let started = PROGRAM
        .replace("use host { Tool,", "use host { Started, Tool,")
        .replace("go: [Go max 8], calls", "go: [Go max 8], began: [Started max 1], calls")
        .replace(
            "    for g in go {",
            "    for b in began { calls.push(Invoke(to: look, tag: \"start\")) }\n    for g in go {",
        );
    d.put("desk.bench", &started);
    let o = d.wb(&live(DESK, &[]), "respond to=nope outcome=done\nprint\n");
    let text = out(&o);
    assert!(
        text.contains("nothing is sent") && text.contains("|start notOffered"),
        "{text}"
    );
    assert_eq!(calls(&d, "desk.log").len(), 1, "{text}");
    let script = "respond to=calls outcome=done text=queued\nwait for=1\nprint\n";
    let o = d.ok(&live(DESK, &[]), script);
    assert!(o.contains("|start done queued"), "{o}");
    assert_eq!(calls(&d, "desk.log").len(), 1, "{o}");
    let o = d.ok(&live(DESK, &[]), "wait for=1\nprint\n");
    assert!(o.contains("|start done "), "{o}");
    assert_eq!(calls(&d, "desk.log").len(), 2, "{o}");
}

/// Settings for a remote server `desk` of `far`, which is sent the tool key.
fn remote(far: &Server) -> String {
    let secrets = format!(r#""a_tool_key": {{"origin": "{}", "env": "{TOOL_KEY}"}}"#, far.origin());
    let desk = format!(r#""desk": {{"url": "{}/mcp", "secret": "a_tool_key"}}"#, far.origin());
    settings(&secrets, &[desk])
}

#[test]
fn a_remote_server_is_called_with_its_key_and_its_session_is_ended() {
    let d = dir("remote");
    for modes in [&[][..], &["legacy"], &["legacy", "events"]] {
        let far = http(modes);
        d.put("s.json", &remote(&far));
        let env = [(TOOL_KEY, Some("tool-key-1234"))];
        let o = d.wb_env(&live(DESK, &["--policy", "allow.json"]), &go(&[0, 1]), &env);
        let text = out(&o);
        assert_eq!(o.status.code(), Some(0), "{modes:?}: {text}");
        assert!(text.contains("|look done ") && text.contains("|file done "), "{text}");
        let sent = far.all();
        assert!(
            sent.iter()
                .all(|r| r.contains("Authorization: Bearer tool-key-1234\r\n")),
            "{sent:?}"
        );
        assert_eq!(sent.iter().filter(|r| r.contains("\"tools/call\"")).count(), 2);
        let ended = |sent: &[String]| sent.last().is_some_and(|r| r.starts_with("DELETE "));
        assert_eq!(ended(&sent), modes.contains(&"legacy"), "{sent:?}");
        // a run refused after the server listed ends the session too
        d.put("desk.bench", &PROGRAM.replace("name: \"read\"", "name: \"gone\""));
        let o = d.wb_env(&live(DESK, &[]), "", &env);
        assert_eq!(o.status.code(), Some(4), "{}", out(&o));
        assert_eq!(ended(&far.all()), modes.contains(&"legacy"), "{:?}", far.all());
        d.put("desk.bench", PROGRAM);
    }
}

fn model_answer(s: &mut std::net::TcpStream, body: &str) {
    let _ = write!(
        s,
        "HTTP/1.1 200 X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
}

#[test]
fn a_live_origin_live_models_and_a_live_server_work_at_once_and_share_the_search() {
    let d = dir("mixed");
    for (said, held) in [("plain words", false), ("tool-key-1234", true)] {
        let api = Server::reading(move |s, _| model_answer(s, said));
        let model = Server::reading(move |s, _| model_answer(s, &chat("m", said)));
        let secrets = format!(r#""a_key": {{"origin": "{}", "env": "WB_TEST_KEY"}}"#, api.origin());
        let file = settings(&secrets, &[child("desk", &[], &[TOOL_KEY])]).replacen(
            '{',
            &format!(
                r#"{{"models": {{"balanced": {{"api": "chat", "url": "{}/v1", "model": "m"}}}}, "#,
                model.origin()
            ),
            1,
        );
        d.put("s.json", &file);
        d.put("mixed.bench", &MIXED.replace("API", &api.origin()));
        let origin = api.origin();
        let args = [
            "run",
            "mixed.bench",
            "--settings",
            "s.json",
            "--live",
            &origin,
            "--live",
            "models",
            "--live",
            "server:desk",
        ];
        let env = [(TOOL_KEY, Some("tool-key-1234"))];
        let o = d.wb_env(&args, "control name=go\nprint\n", &env);
        let text = out(&o);
        assert_eq!(o.status.code(), Some(0), "{text}");
        assert!(text.contains("|call done"), "{text}");
        // a server's variable is searched for in a fetch's and an ask's reply
        for what in ["fetch", "ask"] {
            let expected = if held { "the response held the secret" } else { said };
            assert!(text.contains(&format!("|{what} {expected}")), "{what}: {text}");
        }
        assert!(!text.contains("tool-key-1234"), "{text}");
    }
}

/// The files of `dir` and below that hold any of `values`.
fn holding(dir: &Path, values: &[String]) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(dir).expect("read") {
        let path = entry.expect("entry").path();
        if path.is_dir() {
            found.extend(holding(&path, values));
        } else {
            let bytes = std::fs::read(&path).expect("read");
            if values.iter().any(|v| bytes.windows(v.len()).any(|w| w == v.as_bytes())) {
                found.push(path);
            }
        }
    }
    found
}

#[test]
fn the_canary_a_server_is_given_and_echoes_is_in_nothing() {
    let d = dir("canary");
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).expect("clock").as_nanos();
    let canary = format!("canary/{:x}+{nanos:x}", std::process::id());
    // as it is, and as JSON may spell it
    let spellings = vec![
        canary.clone(),
        canary.replace('/', "\\/"),
        canary.replace('+', "\\u002b"),
        canary.replace('/', "\\/").replace('+', "\\u002b"),
    ];
    d.put("planted", &format!("x{}x", spellings[3]));
    assert_eq!(holding(&d.0, &spellings), [d.0.join("planted")]);
    std::fs::remove_file(d.0.join("planted")).expect("remove");
    let env = [(TOOL_KEY, Some(canary.as_str())), ("WB_TEST_KEY", Some(key()))];
    let flags = ["--policy", "allow.json", "--store", "store.json", "--out", "out"];
    let echo = format!("echo={TOOL_KEY}");
    let ways: [&[&str]; 5] = [&[], &["escapes"], &["unicode"], &["escapes", "unicode"], &["as-error"]];
    for (n, way) in ways.iter().enumerate() {
        let child_modes: Vec<&str> = [echo.as_str()].into_iter().chain(way.iter().copied()).collect();
        let http_modes: Vec<&str> = ["echo=bearer"].into_iter().chain(way.iter().copied()).collect();
        let far = http(&http_modes);
        for (kind, file) in [
            ("child", settings("", &[child("desk", &child_modes, &[TOOL_KEY])])),
            ("http", remote(&far)),
        ] {
            d.put("s.json", &file);
            let script = go(&[0, 1]) + &format!("record file={kind}{n}.json\n");
            for json in [&[][..], &["--json"]] {
                let args = [&live(DESK, &flags)[..], json].concat();
                let o = d.wb_env(&args, &script, &env);
                let text = out(&o);
                assert_eq!(o.status.code(), Some(0), "{kind} {way:?}: {text}");
                assert!(text.contains("the response held the secret"), "{kind} {way:?}: {text}");
                assert!(text.contains("it was sent"), "{kind} {way:?}: {text}");
                assert!(
                    spellings.iter().all(|s| !text.contains(s.as_str())),
                    "{kind} {way:?}: {text}"
                );
            }
            assert!(d.0.join(format!("out/{kind}{n}.json")).exists());
        }
        // the search looked past a call that was made with the key
        assert!(far.all().iter().any(|r| r.contains(&canary)), "{way:?}");
    }
    assert_eq!(holding(&d.0, &spellings), [] as [PathBuf; 0]);
    // a value that cannot be bound is not said either
    d.put("s.json", &settings("", &[child("desk", &[], &[TOOL_KEY])]));
    let spoiled = format!("{canary} spoiled");
    let o = d.wb_env(&live(DESK, &[]), "", &[(TOOL_KEY, Some(&spoiled))]);
    assert_eq!(o.status.code(), Some(4), "{}", out(&o));
    assert!(!out(&o).contains(&canary), "{}", out(&o));
}

#[test]
fn wb_check_no_longer_says_that_a_live_run_refuses_a_tool() {
    use crate::run_fetch::{Dir, out, workbench};
    let d = Dir::new("tools-check");
    workbench(&d, "desk", PROGRAM, "Desk");
    let o = d.wb(&["check", "bench.bench"], "");
    let text = out(&o);
    assert_eq!(o.status.code(), Some(0), "{text}");
    assert!(text.contains("host.tool desk/"), "{text}");
    assert!(!text.contains("refused by `wb run --live`"), "{text}");
}
