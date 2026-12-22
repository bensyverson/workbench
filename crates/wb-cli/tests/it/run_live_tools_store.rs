//! A live tool call that may change something and the kept values (bench/HOST.md `[host.live-tools]`, `[host.outcome]`):
//! a `.reads` its server does not vouch for waits for the store and is held back as any write is.

use crate::run_live::{Dir, out};
use crate::run_live_tools::{DESK, PROGRAM, at, calls, child, dir, go, live, log, program_row, settings};

/// `kind` 0: a write then an unvouched read in one step; 1: the unvouched read; 2: the vouched one; 3: the unvouched
/// read with more kept than the store takes. `KEPT` and `STEP` are where a test adds to it.
const KEEPER: &str = r#"bench 1
use host { Started, Tool, Invoke, Invoked }
use view { Node, View, el, text }

let file: Tool = Tool(server: "desk", name: "write")
let unsure: Tool = Tool(server: "desk", name: "plain", effect: .reads)
let look: Tool = Tool(server: "desk", name: "read", effect: .reads)

record Go { kind: int = 0 }
record State { said: String = "", persist count: int = 0, persist big: String = "" }
pub builder Desk { x: int = 0 }
pub language Desk {
  fn init(p: Desk) -> State { return State() }
  fn step(st: inout State, p: Desk, go: [Go max 8], began: [Started max 1], calls: inout [Invoke max 8], got: [Invoked max 8]) {
    for b in began {
      //started
    }
    for g in go {
      st.count += 1
      if g.kind == 0 {
        calls.push(Invoke(to: file, tag: "file"))
        calls.push(Invoke(to: unsure, tag: "unsure"))
      } else if g.kind == 1 {
        calls.push(Invoke(to: unsure, tag: "unsure"))
      } else if g.kind == 2 {
        calls.push(Invoke(to: look, tag: "look"))
      } else {
        var s = "0123456789"
        for i in 0 ..< 18 { s = s + s }
        st.big = s
        calls.push(Invoke(to: unsure, tag: "unsure"))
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

const STORE: [&str; 4] = ["--policy", "allow.json", "--store", "store.json"];

const PUSH: &str = "control name=go kind=";

fn keeper(name: &str, program: &str, modes: &[&str]) -> Dir {
    let d = dir(name);
    d.put("desk.bench", program);
    let logged = log(&d, "desk.log");
    let modes: Vec<&str> = [logged.as_str()].into_iter().chain(modes.iter().copied()).collect();
    d.put("s.json", &settings("", &[child("desk", &modes, &[])]));
    d
}

/// The names of the tools called, in the order the server got the calls.
fn sent(d: &Dir) -> Vec<String> {
    let name = |call: &String| {
        let after = call.rsplit("\"name\":\"").next().expect("a name");
        after.split('"').next().expect("its end").to_string()
    };
    calls(d, "desk.log").iter().map(name).collect()
}

fn run(d: &Dir, flags: &[&str], script: &str) -> String {
    out(&d.wb(&live(DESK, flags), script))
}

#[test]
fn an_unvouched_read_is_not_sent_where_the_values_cannot_be_kept() {
    let d = keeper("kept-denied", KEEPER, &[]);
    let flags = [&STORE[..], &["--deny", "host.store"]].concat();
    let o = run(&d, &flags, &format!("{PUSH}1\n{PUSH}2\nprint\n"));
    assert!(o.contains("|unsure not performed"), "{o}");
    // what only reads waits for no store
    assert!(o.contains("|look done "), "{o}");
    assert_eq!(sent(&d), ["read"], "{o}");
    // past the most the store takes
    let d = keeper("kept-full", KEEPER, &[]);
    let o = run(&d, &STORE, &format!("{PUSH}3\n"));
    assert!(o.contains("not performed"), "{o:.2000}");
    assert!(sent(&d).is_empty());
}

#[test]
fn an_unvouched_read_the_opening_asked_for_is_judged_so_too() {
    let program = KEEPER.replace("//started", "calls.push(Invoke(to: unsure, tag: \"start\"))");
    let d = keeper("kept-opening", &program, &[]);
    let flags = [&STORE[..], &["--deny", "host.store"]].concat();
    let o = run(&d, &flags, "wait for=1\nprint\n");
    assert!(o.contains("|start not performed"), "{o}");
    assert!(sent(&d).is_empty(), "{o}");
    let o = run(&d, &STORE, "wait for=1\nprint\n");
    assert!(o.contains("|start done "), "{o}");
    assert_eq!(sent(&d), ["plain"], "{o}");
}

#[test]
fn an_unvouched_read_does_not_leave_ahead_of_a_write_pushed_before_it() {
    let d = keeper("kept-order", KEEPER, &[]);
    let o = run(&d, &STORE, &format!("{PUSH}0\nprint\n"));
    assert_eq!(sent(&d), ["write", "plain"], "{o}");
}

#[test]
fn the_file_holds_the_values_as_an_unvouched_read_leaves_a_playing_run() {
    let ticking = KEEPER
        .replace(
            "  fn init(p: Desk) -> State { return State() }\n",
            "  fn clock(p: Desk) -> Clock { return .tick(seconds: 0.05) }\n  fn init(p: Desk) -> State { return State() }\n",
        )
        .replace(
            "    for g in go {\n",
            "    st.count += 1\n    if st.count == 25 { calls.push(Invoke(to: unsure, tag: \"tick\")) }\n    for g in go {\n",
        );
    let d = dir("kept-ticking");
    d.put("desk.bench", &ticking);
    let peek = format!("peek={}", at(&d, "store.json"));
    d.put("s.json", &settings("", &[child("desk", &[&peek], &[])]));
    let o = run(&d, &STORE, "wait for=3\nprint\n");
    let row = o.lines().find(|l| l.contains("tag: \"tick\"), result: ToolResult("));
    assert!(row.is_some_and(|r| r.contains("\\\"count\\\":25")), "{o}");
}

#[test]
fn a_run_an_edit_starts_holds_back_an_unvouched_read_and_repeats_a_vouched_one() {
    // another view title: the edit starts a run
    let edit = "edit file=desk.bench find=\"/// Board\" with=\"/// Panel\"\nwait for=1\nprint\n";
    for (tool, name, repeats) in [
        ("file", "write", false),
        ("unsure", "plain", false),
        ("look", "read", true),
    ] {
        let program = KEEPER.replace("//started", &format!("calls.push(Invoke(to: {tool}, tag: \"start\"))"));
        let d = keeper(&format!("kept-again-{tool}"), &program, &[]);
        let o = run(&d, &STORE, &format!("wait for=1\n{edit}"));
        let expected = if repeats { vec![name, name] } else { vec![name] };
        assert_eq!(sent(&d), expected, "{tool}: {o}");
        assert_eq!(o.contains("|start interrupted"), !repeats, "{tool}: {o}");
    }
}

#[test]
fn a_row_that_names_a_variable_every_server_is_given_takes_it_from_none() {
    let d = dir("kept-shared");
    let desk = child("desk", &["backwards"], &[]);
    for variable in ["HOME", "PATH", "USER"] {
        let vault = program_row("vault", &["true".to_string()], &[variable]);
        d.put("s.json", &settings("", &[desk.clone(), vault]));
        let o = d.wb(&live(DESK, &[]), &go(&[4]));
        let text = out(&o);
        assert_eq!(o.status.code(), Some(0), "{variable}: {text}");
        assert!(text.contains(&format!("{variable}=")), "{variable}: {text}");
    }
    // one that holds a secret of the settings is still withheld
    d.put("desk.bench", PROGRAM);
    let secrets = r#""a_key": {"origin": "https://a.example", "env": "USER"}"#;
    let vault = program_row("vault", &["true".to_string()], &["USER"]);
    d.put("s.json", &settings(secrets, &[desk, vault]));
    let o = d.wb_env(&live(DESK, &[]), &go(&[4]), &[("USER", Some("secret-user-1"))]);
    assert!(!out(&o).contains("USER="), "{}", out(&o));
}
