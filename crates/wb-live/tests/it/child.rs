//! The child process an MCP server runs as, against the tests' own server.

use crate::mcp_server::{self, command};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};
use wb_base::{Value, canonical};
use wb_host::Stopped;
use wb_host::caller::{Listing, Reply};
use wb_host::mcp::{Limits, OpenError, Remote, RemoteRow, Server};
use wb_host::secrets::Secrets;
use wb_host::tool::ToolEffect;
use wb_live::{Curl, Local, Spawn};

const KEY: &str = "sk-canary/0123456789";

/// Generous where nothing is meant to run out: a child is this whole test binary.
fn limits() -> Limits {
    Limits {
        probe: Duration::from_millis(800),
        start: Duration::from_millis(1_500),
        call: Duration::from_millis(1_000),
        end: Duration::from_millis(200),
    }
}

/// A folder of the test's own, removed with it.
struct Dir(PathBuf);

impl Dir {
    fn new() -> Dir {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("wb-live-mcp-{}-{n}", std::process::id()));
        std::fs::create_dir_all(&path).expect("folder");
        Dir(path.canonicalize().expect("folder"))
    }

    fn file(&self, name: &str) -> String {
        self.0.join(name).to_str().expect("UTF-8").to_string()
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn vars(home: &Path, more: &[(&str, &str)]) -> Vec<(OsString, OsString)> {
    let path = std::env::var_os("PATH").expect("PATH");
    let mut out = vec![(OsString::from("PATH"), path), (OsString::from("HOME"), home.into())];
    out.extend(more.iter().map(|(n, v)| (OsString::from(n), OsString::from(v))));
    out
}

struct Given<'a> {
    command: Vec<String>,
    env: &'a [(&'a str, &'a str)],
    vars: &'a [(&'a str, &'a str)],
    withheld: &'a [&'a str],
    limits: Limits,
}

impl<'a> Given<'a> {
    fn new(modes: &[&str]) -> Given<'a> {
        Given {
            command: command(modes),
            env: &[],
            vars: &[],
            withheld: &[],
            limits: limits(),
        }
    }

    fn open(&self, home: &Dir) -> Result<Local, OpenError> {
        let env: Vec<(String, String)> = self.env.iter().map(|(n, v)| (n.to_string(), v.to_string())).collect();
        let withheld: Vec<String> = self.withheld.iter().map(|w| w.to_string()).collect();
        Local::open(Spawn {
            name: "tracker",
            command: &self.command,
            env: &env,
            vars: vars(&home.0, self.vars),
            withheld: &withheld,
            secrets: Secrets::default(),
            limits: self.limits,
        })
    }
}

fn open(modes: &[&str]) -> (Local, Dir) {
    let home = Dir::new();
    let local = Given::new(modes).open(&home).expect("opens");
    (local, home)
}

fn invoke(tool: &str, input: &str) -> Value {
    let to = Value::object([("server", Value::string("tracker")), ("name", Value::string(tool))]);
    Value::object([("to", to), ("input", Value::string(input))])
}

fn said(reply: Reply) -> String {
    match reply {
        Reply::Answered(a) => a.texts.concat(),
        other => panic!("not answered: {other:?}"),
    }
}

fn failed(reply: Reply) -> String {
    match reply {
        Reply::Failed(why) => why,
        other => panic!("not failed: {other:?}"),
    }
}

fn alive(pid: &str) -> bool {
    let mut kill = Command::new("kill");
    kill.args(["-0", pid]).stderr(Stdio::null());
    kill.status().expect("kill runs").success()
}

fn pid_in(file: &str) -> String {
    let pid = std::fs::read_to_string(file).expect("the server wrote its pid");
    assert!(!pid.is_empty());
    pid
}

#[test]
fn a_modern_and_a_legacy_server_list_and_answer() {
    for modes in [&[][..], &["legacy"], &["pages", "banner"], &["legacy", "pages"]] {
        let (mut server, _home) = open(modes);
        assert_eq!(server.listing("read"), Some(Listing::ReadsOnly), "{modes:?}");
        assert_eq!(server.listing("write"), Some(Listing::SaysOtherwise));
        assert_eq!(server.listing("plain"), Some(Listing::Silent));
        assert_eq!(server.listing("absent"), None);
        assert_eq!(server.names(), ["env", "plain", "read", "write"]);
        let reply = server.call(&invoke("read", r#"{"b":2,"a":"x y"}"#), ToolEffect::Reads);
        assert_eq!(said(reply), r#"{"a":"x y","b":2}"#);
    }
}

#[test]
fn a_server_silent_at_the_probe_is_initialized() {
    let (mut server, _home) = open(&["legacy", "deaf-probe"]);
    assert_eq!(said(server.call(&invoke("read", "{}"), ToolEffect::Reads)), "{}");
}

#[test]
fn a_late_answer_to_the_probe_still_decides() {
    let dir = Dir::new();
    let log = dir.file("log");
    let (mut server, _home) = open(&["late-discover", &format!("log={log}")]);
    assert_eq!(said(server.call(&invoke("read", "{}"), ToolEffect::Reads)), "{}");
    let sent = std::fs::read_to_string(&log).expect("log");
    assert!(!sent.contains("notifications/initialized"), "{sent}");
}

#[test]
fn a_process_that_ends_at_the_probe_is_started_once_more() {
    let dir = Dir::new();
    let log = dir.file("log");
    let (mut server, _home) = open(&["legacy", "ends-at-probe", &format!("log={log}")]);
    assert_eq!(said(server.call(&invoke("read", "{}"), ToolEffect::Reads)), "{}");
    let sent = std::fs::read_to_string(&log).expect("log");
    assert_eq!(sent.matches("server/discover").count(), 1, "{sent}");
}

#[test]
fn a_listing_with_no_end_stops() {
    for mode in ["loops", "endless"] {
        let home = Dir::new();
        let why = Given::new(&[mode]).open(&home).err().expect("refused");
        assert!(matches!(why, OpenError::Server(_)), "{why:?}");
    }
}

#[test]
fn a_server_that_never_answers_stops_the_start_and_is_ended() {
    let dir = Dir::new();
    let pid = dir.file("pid");
    let mut given = Given::new(&["never-reads", &format!("pid={pid}")]);
    given.limits.probe = Duration::from_millis(200);
    given.limits.start = Duration::from_millis(600);
    let began = Instant::now();
    let why = given.open(&dir).err().expect("no start");
    assert!(began.elapsed() < Duration::from_millis(1_800), "{:?}", began.elapsed());
    let OpenError::Server(why) = why else {
        panic!("not the server: {why:?}");
    };
    assert!(why.contains("by hand"), "{why}");
    assert!(!alive(&pid_in(&pid)));
}

#[test]
fn a_child_that_never_reads_does_not_hold_a_large_call() {
    let dir = Dir::new();
    let pid = dir.file("pid");
    // answers the start, then stops reading
    let script = r#"printf %s "$$" > "$1"
read -r line
printf '{"jsonrpc":"2.0","id":1,"result":{"supportedVersions":["2026-07-28"]}}\n'
read -r line
printf '{"jsonrpc":"2.0","id":2,"result":{"tools":[{"name":"read"}]}}\n'
exec sleep 20"#;
    let mut given = Given::new(&[]);
    given.command = ["/bin/sh", "-c", script, "sh", &pid].map(str::to_owned).to_vec();
    let mut server = given.open(&dir).expect("opens");
    let input = format!("{{\"a\":\"{}\"}}", "x".repeat(200_000));
    let began = Instant::now();
    let why = failed(server.call(&invoke("read", &input), ToolEffect::Writes));
    assert!(why.ends_with("it may have been done"), "{why}");
    drop(server);
    assert!(began.elapsed() < Duration::from_millis(1_800), "{:?}", began.elapsed());
    assert!(!alive(&pid_in(&pid)));
}

#[test]
fn a_call_past_its_time_is_cancelled_and_its_late_answer_is_not_the_next_calls() {
    let dir = Dir::new();
    let log = dir.file("log");
    let (mut server, _home) = open(&["late", &format!("log={log}")]);
    let why = failed(server.call(&invoke("write", r#"{"n":1}"#), ToolEffect::Writes));
    assert_eq!(why, "no answer in time; it may have been done");
    // the server answers the first now, before the second
    assert_eq!(
        said(server.call(&invoke("read", r#"{"n":2}"#), ToolEffect::Reads)),
        r#"{"n":2}"#
    );
    let sent = std::fs::read_to_string(&log).expect("log");
    assert_eq!(sent.matches("notifications/cancelled").count(), 1, "{sent}");
    assert_eq!(sent.matches("tools/call").count(), 2, "nothing twice: {sent}");
}

#[test]
fn a_second_answer_is_not_the_next_calls() {
    let (mut server, _home) = open(&["twice"]);
    for n in 1..4 {
        let input = format!("{{\"n\":{n}}}");
        assert_eq!(said(server.call(&invoke("read", &input), ToolEffect::Reads)), input);
    }
}

#[test]
fn a_legacy_servers_ping_is_answered_and_its_other_requests_refused() {
    let dir = Dir::new();
    let log = dir.file("log");
    let (mut server, _home) = open(&["legacy", "asks", &format!("log={log}")]);
    assert_eq!(said(server.call(&invoke("read", "{}"), ToolEffect::Reads)), "{}");
    // the answers are written behind the reply: the child has them by the time it is ended
    drop(server);
    let sent = std::fs::read_to_string(&log).expect("log");
    assert!(sent.contains(r#"{"id":"p","jsonrpc":"2.0","result":{}}"#), "{sent}");
    assert!(
        sent.contains(r#""code":-32601"#) && sent.contains(r#""id":7"#),
        "{sent}"
    );
}

#[test]
fn a_server_that_ends_mid_call_is_not_started_again() {
    let (mut server, _home) = open(&["closes"]);
    let why = failed(server.call(&invoke("write", "{}"), ToolEffect::Writes));
    assert!(why.ends_with("it may have been done"), "{why}");
    let why = failed(server.call(&invoke("write", "{}"), ToolEffect::Writes));
    assert_eq!(why, "the server had ended; nothing was sent");
}

#[test]
fn a_line_with_no_end_ends_the_server() {
    let dir = Dir::new();
    let pid = dir.file("pid");
    let (mut server, _home) = open(&["endless-line", &format!("pid={pid}")]);
    assert_eq!(
        server.call(&invoke("read", "{}"), ToolEffect::Reads),
        Reply::Refused(Stopped::TooLarge)
    );
    assert!(!alive(&pid_in(&pid)));
    let why = failed(server.call(&invoke("read", "{}"), ToolEffect::Reads));
    assert_eq!(why, "the server had ended; nothing was sent");
}

#[test]
fn dropping_it_ends_a_child_that_ignores_its_closed_stdin() {
    let dir = Dir::new();
    let pid = dir.file("pid");
    let (server, _home) = open(&["stubborn", &format!("pid={pid}")]);
    assert!(alive(&pid_in(&pid)));
    let began = Instant::now();
    drop(server);
    assert!(began.elapsed() < Duration::from_millis(1_500), "{:?}", began.elapsed());
    assert!(!alive(&pid_in(&pid)));
}

#[test]
fn the_child_starts_at_home_with_a_named_environment_alone() {
    let home = Dir::new();
    let mut given = Given::new(&["backwards"]);
    given.vars = &[
        ("PATH", "rel:/usr/bin::/bin"),
        ("LANG", "C"),
        ("OTHER_SECRET", "other-secret-99"),
        ("LC_ALL", "held-elsewhere-1"),
        ("https_proxy", "http://proxy:1"),
        ("TERM", "dumb"),
    ];
    given.withheld = &["LC_ALL"];
    given.env = &[("TERM", "row-term-1")];
    let mut server = given.open(&home).expect("opens");
    let seen = said(server.call(&invoke("env", "{}"), ToolEffect::Reads));
    assert!(seen.starts_with(&format!("cwd={}\n", home.0.display())), "{seen}");
    let backwards = |v: &str| v.chars().rev().collect::<String>();
    assert!(
        seen.contains(&format!("\nPATH={}\n", backwards("/usr/bin:/bin"))),
        "{seen}"
    );
    assert!(
        seen.contains("\nLANG=C") && seen.contains(&format!("\nTERM={}", backwards("row-term-1"))),
        "{seen}"
    );
    assert!(seen.contains("\nhttps_proxy="), "{seen}");
    assert!(!seen.contains("OTHER_SECRET") && !seen.contains("LC_ALL"), "{seen}");
    assert!(!seen.contains("CARGO"), "{seen}");
}

#[test]
fn a_key_the_server_echoes_is_held_raw_or_escaped() {
    for modes in [&[][..], &["escapes"]] {
        let home = Dir::new();
        let mut given = Given::new(modes);
        given.env = &[("TRACKER_KEY", KEY)];
        let mut server = given.open(&home).expect("opens");
        let why = failed(server.call(&invoke("env", "{}"), ToolEffect::Writes));
        assert_eq!(why, "the response held the secret; it was sent", "{modes:?}");
    }
}

#[test]
fn a_variable_with_no_usable_value_does_not_bind_and_is_not_repeated() {
    for bad in ["", "short", "has a space in it", "new\nline-value"] {
        let home = Dir::new();
        let env = [("TRACKER_KEY", bad)];
        let mut given = Given::new(&[]);
        given.env = &env;
        let why = given.open(&home).err().expect("refused");
        let OpenError::Binds(why) = why else {
            panic!("not the binding: {why:?}");
        };
        assert!(why.contains("TRACKER_KEY"), "{why}");
        assert!(bad.is_empty() || !why.contains(bad), "{why}");
    }
}

#[test]
fn only_an_absolute_program_or_a_name_of_an_absolute_path_entry_is_run() {
    let home = Dir::new();
    let planted = home.0.join("planted");
    std::fs::write(&planted, "#!/bin/sh\ntouch ran\n").expect("write");
    std::fs::set_permissions(&planted, std::os::unix::fs::PermissionsExt::from_mode(0o755)).expect("mode");
    // a bare name that no absolute folder of `PATH` has is a server that does not start
    for (command, binds) in [
        (vec!["./planted"], true),
        (vec!["sub/planted"], true),
        (Vec::new(), true),
        (vec!["planted"], false),
    ] {
        let mut given = Given::new(&[]);
        given.command = command.iter().map(|c| c.to_string()).collect();
        given.vars = &[("PATH", ".:")];
        let why = given.open(&home).err().expect("refused");
        assert_eq!(matches!(why, OpenError::Binds(_)), binds, "{command:?}: {why:?}");
    }
    assert!(!home.0.join("ran").exists());
}

#[test]
fn no_shell_reads_the_command() {
    let home = Dir::new();
    let mut given = Given::new(&[]);
    given.command.push("; touch ran".into());
    given.command.push("$(touch ran)".into());
    given.open(&home).expect("the arguments are only arguments");
    assert!(!home.0.join("ran").exists());
}

#[test]
fn a_remote_server_is_asked_by_curl_and_its_session_ended() {
    for modes in [&[][..], &["events"], &["legacy"], &["legacy", "events", "pages"]] {
        let loopback = mcp_server::http(modes);
        let url = format!("{}/mcp", loopback.origin());
        let curl = Curl::new(
            vars(&std::env::temp_dir(), &[]),
            &[],
            wb_live::Limits::default(),
            std::env::temp_dir(),
        );
        let row = RemoteRow {
            name: "tracker",
            url: &url,
            origin: &loopback.origin(),
            secret: None,
        };
        let began = Instant::now();
        let mut server =
            Remote::open(row, Box::new(curl), Secrets::default(), limits(), &|| began.elapsed()).expect("opens");
        let reply = server.call(&invoke("read", r#"{"region":"west"}"#), ToolEffect::Reads);
        assert_eq!(
            said(reply),
            canonical(&Value::object([("region", Value::string("west"))]))
        );
        drop(server);
        let requests = loopback.all();
        let last = requests.last().expect("requests");
        assert_eq!(last.starts_with("DELETE /mcp"), modes.contains(&"legacy"), "{last}");
        let call = requests.iter().find(|r| r.contains("tools/call")).expect("a call");
        assert_eq!(
            call.contains("Mcp-Param-Region: west"),
            !modes.contains(&"legacy"),
            "{call}"
        );
    }
}

#[test]
fn a_server_that_never_answers_a_call_is_given_up_on_each_time() {
    let home = Dir::new();
    let mut given = Given::new(&["never-answers"]);
    given.limits.call = Duration::from_millis(300);
    let mut server = given.open(&home).expect("opens");
    for effect in [ToolEffect::Reads, ToolEffect::Reads] {
        assert_eq!(failed(server.call(&invoke("read", "{}"), effect)), "no answer in time");
    }
}

#[test]
fn a_key_pasted_where_a_variables_name_goes_is_not_printed_back() {
    let home = Dir::new();
    let env = [("A_NAME", "long-enough-value"), ("ghp_PASTEDKEY0123456789", "")];
    let mut given = Given::new(&[]);
    given.env = &env;
    let why = given.open(&home).err().expect("refused");
    let OpenError::Binds(why) = why else {
        panic!("not the binding: {why:?}");
    };
    assert!(!why.contains("PASTEDKEY"), "{why}");
    assert!(why.contains("entry 2 of `env`"), "{why}");
}

#[test]
fn a_legacy_server_over_curl_that_is_late_is_told_to_stop() {
    let loopback = mcp_server::http(&["legacy", "never-answers"]);
    let url = format!("{}/mcp", loopback.origin());
    let curl = Curl::new(
        vars(&std::env::temp_dir(), &[]),
        &[],
        wb_live::Limits::default(),
        std::env::temp_dir(),
    );
    let row = RemoteRow {
        name: "tracker",
        url: &url,
        origin: &loopback.origin(),
        secret: None,
    };
    let mut limits = limits();
    limits.call = Duration::from_millis(400);
    let began = Instant::now();
    let mut server = Remote::open(row, Box::new(curl), Secrets::default(), limits, &|| began.elapsed()).expect("opens");
    let why = failed(server.call(&invoke("read", "{}"), ToolEffect::Writes));
    assert_eq!(why, "no answer in time; it may have been done");
    let cancelled = |r: &&String| r.contains("notifications/cancelled");
    assert_eq!(loopback.all().iter().filter(cancelled).count(), 1);
}
