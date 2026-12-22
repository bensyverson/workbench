//! Verification probes of `wb run --live` (leaf NOtoh0). Loopback only.

use crate::run_live::{Dir, live, out};

#[allow(clippy::duplicate_mod)]
#[path = "../../../wb-live/tests/it/server.rs"]
mod server;

/// One keyed request as the run opens, with `METHOD`.
const KEYED: &str = r#"bench 1
use host { Endpoint, Fetch, Fetched, Secret, Started }
use view { Node, View, el, text }

let api: Endpoint = Endpoint(origin: "API", auth: .bearer(key: Secret(name: "a_key")))

record State { said: String = "" }
pub builder Calls { x: int = 0 }
pub language Calls {
  fn init(p: Calls) -> State { return State() }
  fn step(st: inout State, p: Calls, s: [Started max 1], asks: inout [Fetch max 2], got: [Fetched max 2]) {
    for x in s { asks.push(Fetch(to: api, method: .METHOD, path: "/x", tag: "go")) }
    for a in got {
      st.said = match a {
        .done(request, response) => "status {response.status}"
        .refused(request, why) => "{why}"
        .failed(request, why) => why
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

/// A first script line that does not parse was meant to answer the opening's write. The script is refused, so nothing
/// should leave.
#[test]

fn a_script_line_that_fails_stops_what_is_sent() {
    for more in [
        &["--policy", "policy.json"][..],
        &["--policy", "policy.json", "--diagnostics"],
    ] {
        let (d, api) = Dir::new("rev-v-typo");
        let origin = api.server.origin();
        let o = d.wb(
            &live(&origin, "start.bench", more),
            "respnd to=asks outcome=done status=299\nprint\n",
        );
        assert_eq!(api.server.connections(), 0, "{more:?}: {}", out(&o));
    }
}

#[test]
fn a_respond_to_a_port_that_is_none_stops_what_is_sent_and_an_expect_that_fails_does_not() {
    let policy = &["--policy", "policy.json"][..];
    for (script, sent) in [
        ("respond to=nobody outcome=done status=299\nprint\n", 0),
        ("print\nrespond to=nobody outcome=done status=299\nprint\n", 1),
        ("expect text=\"not there\"\nprint\n", 1),
    ] {
        let (d, api) = Dir::new("rev-v-port");
        let origin = api.server.origin();
        let o = d.wb(&live(&origin, "start.bench", policy), script);
        assert_eq!(api.server.connections(), sent, "{script}: {}", out(&o));
        assert_eq!(
            out(&o).contains("a line of the script failed"),
            sent == 0,
            "{script}: {}",
            out(&o)
        );
    }
}

#[test]
fn a_comment_or_blank_first_line_leaves_the_opening_waiting_for_the_respond() {
    let (d, api) = Dir::new("rev-v-comment");
    let origin = api.server.origin();
    let o = d.ok(
        &live(&origin, "start.bench", &["--policy", "policy.json", "--diagnostics"]),
        "# answered here\n\nrespond to=asks outcome=done status=299\nwait for=1\nprint\n",
    );
    assert_eq!(api.server.connections(), 0, "{o}");
    assert!(o.contains("|start 299"), "{o}");
}

/// A HEAD has no body to search: a `content-encoding` on its reply hides nothing.
#[test]

fn a_reply_with_no_body_has_no_encoding_to_fear() {
    let d = Dir::new("rev-v-head").0;
    let server = server::Server::answering(
        b"HTTP/1.1 200 X\r\nContent-Encoding: gzip\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
    );
    let origin = server.origin();
    d.put("h.bench", &KEYED.replace("API", &origin).replace("METHOD", "head"));
    d.put(
        "settings.json",
        &format!(r#"{{"secrets": {{"a_key": {{"origin": "{origin}", "env": "WB_TEST_KEY"}}}}}}"#),
    );
    let o = d.ok(&live(&origin, "h.bench", &[]), "wait for=1\nprint\n");
    assert!(o.contains("status 200"), "{o}");
}

#[test]
fn a_program_that_polls_under_the_cap_is_answered_each_time() {
    let (d, api) = Dir::new("rev-v-poll");
    let origin = api.server.origin();
    let o = d.ok(
        &live(&origin, "calls.bench", &["--live-most", "3"]),
        "control name=go kind=0\ncontrol name=go kind=0\ncontrol name=go kind=0\nprint\n",
    );
    assert_eq!(api.server.connections(), 3, "{o}");
    assert!(!o.contains("limited"), "{o}");
}
