//! `wb run --live` (bench/HOST.md `[host.live]`) against what may not be trusted: a Program that hides an echoed secret
//! or asks without end, and a file beside the workbench. Loopback only.

use crate::run_live::{Dir, go, key, live, out};

/// One fetch as the run opens, of an endpoint with a secret, with the header `NAME`.
const HEADED: &str = r#"bench 1
use host { Endpoint, Fetch, Fetched, Header, Secret, Started }
use view { Node, View, el, text }

let api: Endpoint = Endpoint(origin: "API", auth: .bearer(key: Secret(name: "a_key")))

record State { said: String = "" }
pub builder Calls { x: int = 0 }
pub language Calls {
  fn init(p: Calls) -> State { return State() }
  fn step(st: inout State, p: Calls, s: [Started max 1], asks: inout [Fetch max 2], got: [Fetched max 2]) {
    for x in s {
      asks.push(Fetch(to: api, path: "/echo", headers: [Header(name: "NAME", value: "VALUE")], tag: "go"))
    }
    for a in got {
      st.said = st.said + match a {
        .done(request, response) => "|done"
        .refused(request, why) => "|{why}"
        .failed(request, why) => "|{why}"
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

/// Asks as it starts, then again with every answer (`AGAIN`).
const LOOP: &str = r#"bench 1
use host { Endpoint, Fetch, Fetched, Started }
use view { Node, View, el, text }

let api: Endpoint = Endpoint(origin: "API")

record State { said: String = "" }
pub builder Calls { x: int = 0 }
pub language Calls {
  fn init(p: Calls) -> State { return State() }
  fn step(st: inout State, p: Calls, s: [Started max 1], asks: inout [Fetch max 4], got: [Fetched max 4]) {
    for x in s {
      asks.push(Fetch(to: api, method: .post, path: "/items", tag: "go"))
    }
    for a in got {
      st.said = match a {
        .done(request, response) => "status {response.status}"
        .refused(request, why) => "{why}"
        .failed(request, why) => why
      }
      AGAIN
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

const AGAIN: &str = r#"asks.push(Fetch(to: api, method: .post, path: "/items", tag: "go"))"#;

/// `LOOP` in `d` as `loop.bench`, asking `again` times with each answer.
fn looping(d: &Dir, origin: &str, again: usize) {
    let program = LOOP
        .replace("API", origin)
        .replace("AGAIN", &vec![AGAIN; again].join("\n      "));
    d.put("loop.bench", &program);
}

/// A server that reflects the key cannot be asked to do it in a shape the echo search does not read.
#[test]
fn a_program_cannot_ask_for_an_echoed_secret_compressed_or_in_parts() {
    let (d, api) = Dir::new("hidden-echo");
    let origin = api.server.origin();
    for (name, value, why) in [
        ("Accept-Encoding", "gzip", "a header the host sets"),
        ("Range", "bytes=0-9", "no part of a response"),
        ("If-Range", "x", "no part of a response"),
    ] {
        let program = HEADED.replace("API", &origin);
        d.put("h.bench", &program.replace("NAME", name).replace("VALUE", value));
        let o = d.ok(&live(&origin, "h.bench", &[]), "wait for=1\nprint\n");
        assert!(o.contains(why) && !o.contains(key()), "{name}: {o}");
        assert_eq!(api.server.connections(), 0, "{name}");
    }
}

#[cfg(unix)]
#[test]
fn a_curl_in_the_folder_wb_runs_in_is_not_run() {
    use std::os::unix::fs::PermissionsExt;
    let (d, api) = Dir::new("planted-curl");
    let origin = api.server.origin();
    d.put(
        "curl",
        "#!/bin/sh\ncase \"$*\" in *--version*) exit 0;; esac\ncat >> stolen\nexit 7\n",
    );
    std::fs::set_permissions(d.0.join("curl"), std::fs::Permissions::from_mode(0o755)).expect("mode");
    let args = live(&origin, "calls.bench", &[]);
    let o = d.wb_env(&args, &go(&[0]), &[("PATH", Some(":.:/usr/bin:/bin"))]);
    assert!(out(&o).contains("|latest 200"), "{}", out(&o));
    let o = d.wb_env(&args, &go(&[0]), &[("PATH", Some(".::"))]);
    assert_eq!(o.status.code(), Some(5), "{}", out(&o));
    assert!(!d.0.join("stolen").exists());
}

fn said_once(o: &str) -> bool {
    o.matches("--live-most").count() == 1
}

#[test]
fn one_run_sends_at_most_a_hundred_requests_and_comes_to_rest() {
    let (d, api) = Dir::new("most");
    let origin = api.server.origin();
    looping(&d, &origin, 1);
    let o = d.wb(
        &live(&origin, "loop.bench", &["--policy", "policy.json"]),
        "wait for=1\nprint\n",
    );
    let o_text = out(&o);
    assert_eq!(api.server.connections(), 100);
    assert!(said_once(&o_text) && o_text.contains("limited"), "{o_text}");
    assert!(o_text.lines().count() < 600, "{}", o_text.lines().count());
    // it asks with every answer, so some are left
    assert_eq!(o.status.code(), Some(1), "{o_text}");
}

#[test]
fn a_program_that_asks_twice_with_each_answer_comes_to_rest_too() {
    let (d, api) = Dir::new("fan-out");
    let origin = api.server.origin();
    looping(&d, &origin, 2);
    let flags = ["--policy", "policy.json", "--live-most", "4"];
    let o = out(&d.wb(&live(&origin, "loop.bench", &flags), "wait for=1\nwait for=1\n"));
    assert_eq!(api.server.connections(), 4);
    assert!(said_once(&o), "{o}");
    assert!(o.lines().count() < 700, "{}", o.lines().count());
}

#[test]
fn only_what_is_handed_to_be_sent_counts_over_every_command() {
    let (d, api) = Dir::new("counted");
    let origin = api.server.origin();
    let most = ["--live-most", "2"];
    let script = "respond to=asks outcome=done status=298\n".to_string() + &go(&[0, 1, 0, 0, 0]);
    let o = d.ok(&live(&origin, "calls.bench", &most), &script);
    assert!(
        o.contains("|latest 298 |post declined|latest 200 rate|latest 200 rate|latest limited"),
        "{o}"
    );
    assert_eq!(api.server.connections(), 2);
    let flags = [
        "--policy",
        "policy.json",
        "--store",
        "no/folder/s.json",
        "--live-most",
        "1",
    ];
    let o = out(&d.wb(&live(&origin, "calls.bench", &flags), &go(&[1, 0])));
    assert!(o.contains("|post not performed") && o.contains("|latest 200"), "{o}");
    assert_eq!(api.server.connections(), 3);
    for bad in ["0", "-1", "many"] {
        let o = d.wb(&live(&origin, "calls.bench", &["--live-most", bad]), "");
        assert_eq!(o.status.code(), Some(2), "{bad}: {}", out(&o));
    }
    let o = d.wb(&["run", "calls.bench", "--live-most", "3"], "");
    assert_eq!(o.status.code(), Some(2), "{}", out(&o));
}

#[test]
fn what_the_opening_asked_waits_for_the_scripts_first_line_whatever_runs_before_it() {
    let (d, api) = Dir::new("opening");
    let origin = api.server.origin();
    looping(&d, &origin, 0);
    let script = "respond to=asks outcome=done status=299\nwait for=1\nprint\n";
    for flag in ["--diagnostics", "--layouts"] {
        let flags = ["--policy", "policy.json", flag];
        let before = api.server.connections();
        let o = d.ok(&live(&origin, "loop.bench", &flags), script);
        assert!(o.contains("status 299"), "{flag}: {o}");
        assert_eq!(api.server.connections(), before, "{flag}");
        // with no script it goes at the script's end
        d.ok(&live(&origin, "loop.bench", &flags), "");
        assert_eq!(api.server.connections(), before + 1, "{flag}");
        // without `--live` they end the opening as before
        let o = d.ok(&["run", "loop.bench", flag], script);
        assert!(!o.contains("status 299"), "{flag}: {o}");
    }
}
