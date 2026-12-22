//! One test for each row of the transport's table (project/2026-12-22-live-fetch-slice-design.md).

use crate::server::Server;
use std::ffi::OsString;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use wb_host::live::{FETCH_TIME, Failure, Method, Request, Response, Transport};
use wb_live::{Curl, Limits};

const OK: &[u8] = b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nhi";
const SHORT: Limits = Limits {
    connect: Duration::from_secs(1),
};

/// A folder of the test's own, removed with it.
struct Dir(PathBuf);

impl Dir {
    fn new() -> Dir {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("wb-live-test-{}-{n}", std::process::id()));
        std::fs::create_dir_all(&path).expect("folder");
        Dir(path)
    }

    fn entries(&self) -> usize {
        std::fs::read_dir(&self.0).expect("read").count()
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn vars(more: &[(&str, &str)]) -> Vec<(OsString, OsString)> {
    let path = std::env::var_os("PATH").expect("PATH");
    let mut out = vec![(OsString::from("PATH"), path)];
    out.extend(more.iter().map(|(n, v)| (OsString::from(n), OsString::from(v))));
    out
}

fn curl_with(more: &[(&str, &str)], limits: Limits, scratch: &Path) -> Curl {
    Curl::new(vars(more), &[], limits, scratch.to_path_buf())
}

fn curl() -> Curl {
    curl_with(&[], Limits::default(), &std::env::temp_dir())
}

fn get(url: String) -> Request {
    Request {
        method: Method::Get,
        url,
        headers: Vec::new(),
        body: Vec::new(),
        most: 1 << 20,
        time: FETCH_TIME,
    }
}

/// A GET that has a second for the whole exchange.
fn hurried(url: String) -> Request {
    Request {
        time: Duration::from_secs(1),
        ..get(url)
    }
}

fn header(request: &mut Request, name: &str, value: &str) {
    request.headers.push((name.to_string(), value.to_string()));
}

fn send(request: &Request) -> Result<Response, Failure> {
    curl().send(request)
}

#[test]
fn the_request_leaves_as_it_was_built() {
    let s = Server::answering(OK);
    // what curl would expand, resolve or add: globs, dot segments, a content type, Expect (past a megabyte)
    let mut r = get(format!("{}/a[1-3]/{{x,y}}/%2e%2e/c/../b?q=%20&e=", s.origin()));
    r.method = Method::Post;
    r.body = vec![b'x'; 2_000_000];
    r.most = 100;
    header(&mut r, "X-One", "1");
    header(&mut r, "X-One", "2");
    header(&mut r, "user-agent", "wb/0");
    let got = send(&r).expect("sent");
    assert_eq!((got.status, got.body.as_slice()), (200, &b"hi"[..]));
    let head = format!(
        "POST /a[1-3]/{{x,y}}/%2e%2e/c/../b?q=%20&e= HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nAccept: */*\r\nX-One: 1\r\nX-One: 2\r\n\
         user-agent: wb/0\r\nContent-Length: 2000000\r\n\r\n",
        s.port
    );
    let sent = s.request();
    assert_eq!(&sent[..head.len()], head);
    assert_eq!(sent.len(), head.len() + 2_000_000);
}

#[test]
fn a_header_value_is_sent_as_it_is() {
    let s = Server::answering(OK);
    let mut r = get(format!("{}/", s.origin()));
    header(&mut r, "X-Empty", "");
    header(&mut r, "X-Blank", "  ");
    header(&mut r, "X-Quoted", "a \"b\" \\n \\\\ \tc #d");
    header(&mut r, "X-At", "@/etc/hosts");
    header(&mut r, "X-Semi", "a;");
    header(&mut r, "Content-Type", "a/b");
    header(&mut r, "Accept", "");
    send(&r).expect("sent");
    let sent = s.request();
    for line in [
        "X-Empty:\r\n",
        "X-Blank:\r\n",
        "X-Quoted: a \"b\" \\n \\\\ \tc #d\r\n",
        "X-At: @/etc/hosts\r\n",
        "X-Semi: a;\r\n",
        "Content-Type: a/b\r\n",
        "Accept:\r\n",
    ] {
        assert!(sent.contains(line), "{line:?} in {sent:?}");
    }
}

#[test]
fn a_body_is_sent_byte_for_byte_from_a_private_folder_that_is_removed() {
    let scratch = Dir::new();
    let seen: Arc<Mutex<Vec<u32>>> = Arc::default();
    let (modes, dir) = (seen.clone(), scratch.0.clone());
    let s = Server::new(move |stream| {
        for e in std::fs::read_dir(&dir).expect("read") {
            let mode = e.expect("entry").metadata().expect("metadata").permissions().mode();
            modes.lock().expect("modes").push(mode & 0o777);
        }
        let _ = stream.write_all(OK);
    });
    let mut r = get(format!("{}/", s.origin()));
    r.method = Method::Put;
    r.body = b"a\0b\r\n@c\"\xff".to_vec();
    curl_with(&[], Limits::default(), &scratch.0).send(&r).expect("sent");
    assert!(
        s.request_bytes().ends_with(b"\r\n\r\na\0b\r\n@c\"\xff"),
        "{:?}",
        s.request()
    );
    assert_eq!(*seen.lock().expect("modes"), [0o700]);
    assert_eq!(scratch.entries(), 0);
}

#[test]
fn a_write_with_no_body_says_its_length_and_no_content_type() {
    for (method, length) in [(Method::Post, true), (Method::Patch, true), (Method::Delete, false)] {
        let s = Server::answering(OK);
        let mut r = get(format!("{}/", s.origin()));
        r.method = method;
        send(&r).expect("sent");
        let sent = s.request();
        assert!(sent.starts_with(&format!("{} / HTTP/1.1\r\n", method.name())), "{sent}");
        assert_eq!(sent.contains("Content-Length: 0\r\n"), length, "{sent}");
        assert!(!sent.contains("Content-Type"), "{sent}");
    }
}

#[test]
fn a_head_takes_no_body_whatever_length_it_is_told() {
    let s = Server::answering(b"HTTP/1.1 200 OK\r\nContent-Length: 999999999\r\nX-A: 1\r\n\r\n");
    let mut r = get(format!("{}/", s.origin()));
    r.method = Method::Head;
    let got = send(&r).expect("sent");
    assert_eq!((got.status, got.body.len()), (200, 0));
    assert!(s.request().starts_with("HEAD / "));
}

#[test]
fn the_persons_curlrc_is_not_read() {
    let home = Dir::new();
    let other = Server::answering(OK);
    let rc = format!("header = \"X-From-Rc: 1\"\nurl = \"{}/rc\"\n", other.origin());
    std::fs::write(home.0.join(".curlrc"), rc).expect("write");
    let s = Server::answering(OK);
    let path = home.0.to_str().expect("path");
    let c = curl_with(
        &[("HOME", path), ("CURL_HOME", path), ("XDG_CONFIG_HOME", path)],
        Limits::default(),
        &home.0,
    );
    c.send(&get(format!("{}/", s.origin()))).expect("sent");
    assert!(!s.request().contains("X-From-Rc"));
    assert_eq!(other.connections(), 0);
}

#[test]
fn a_loopback_request_goes_to_no_proxy() {
    let proxy = Server::answering(OK);
    let s = Server::answering(OK);
    let p = proxy.origin();
    let c = curl_with(
        &[
            ("http_proxy", &p),
            ("HTTP_PROXY", &p),
            ("ALL_PROXY", &p),
            ("all_proxy", &p),
            ("https_proxy", &p),
        ],
        Limits::default(),
        &std::env::temp_dir(),
    );
    c.send(&get(format!("{}/", s.origin()))).expect("sent");
    assert_eq!((s.connections(), proxy.connections()), (1, 0));
}

#[test]
fn only_http_and_https_are_asked() {
    let s = Server::answering(OK);
    for url in ["file:///etc/hosts".to_string(), format!("ftp://127.0.0.1:{}/", s.port)] {
        assert!(matches!(send(&get(url.clone())), Err(Failure::NotSent(_))), "{url}");
    }
    assert_eq!(s.connections(), 0);
}

#[test]
fn a_redirect_comes_back_and_is_not_followed() {
    let other = Server::answering(OK);
    let to = format!("{}/x", other.origin());
    let location = to.clone();
    let s = Server::new(move |stream| {
        let _ = write!(
            stream,
            "HTTP/1.1 307 Temporary\r\nLocation: {location}\r\nContent-Length: 0\r\n\r\n"
        );
    });
    let mut r = get(format!("{}/", s.origin()));
    r.method = Method::Post;
    header(&mut r, "Authorization", "Bearer k3y-V4LUE-0123456789");
    let got = send(&r).expect("sent");
    assert_eq!(got.status, 307);
    assert!(got.headers.contains(&("Location".to_string(), to)), "{:?}", got.headers);
    assert_eq!(other.connections(), 0);
}

#[test]
fn the_last_block_that_is_no_1xx_is_the_response_and_trailers_are_not_headers() {
    let s = Server::answering(
        b"HTTP/1.1 103 Early\r\nX-Early: 1\r\n\r\nHTTP/1.1 201 Made\r\nX-A:  a b \r\nTransfer-Encoding: chunked\r\n\r\n\
          2\r\nhi\r\n0\r\nX-Trailer: t\r\n\r\n",
    );
    let got = send(&get(format!("{}/", s.origin()))).expect("sent");
    assert_eq!((got.status, got.body.as_slice()), (201, &b"hi"[..]));
    let names: Vec<&str> = got.headers.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(names, ["X-A", "Transfer-Encoding"]);
    assert_eq!(got.headers[0].1, "a b");
    // the echo search reads every byte said, the parts not kept among them
    let head = String::from_utf8_lossy(&got.head);
    assert!(head.contains("X-Early") && head.contains("X-Trailer"), "{head}");
}

#[test]
fn a_body_past_the_most_is_too_large_and_an_endless_one_ends() {
    let s = Server::answering(b"HTTP/1.1 200 OK\r\nContent-Length: 11\r\n\r\n01234567890");
    let mut r = get(format!("{}/", s.origin()));
    r.most = 10;
    assert_eq!(send(&r), Err(Failure::TooLarge));
    let endless = Server::new(|stream| {
        let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n");
        while stream.write_all(b"5\r\nabcde\r\n").is_ok() {}
    });
    let mut r = get(format!("{}/", endless.origin()));
    r.most = 1000;
    assert_eq!(send(&r), Err(Failure::TooLarge));
    // what must still work: a body of just the most
    let s = Server::answering(b"HTTP/1.1 200 OK\r\nContent-Length: 10\r\n\r\n0123456789");
    let mut r = get(format!("{}/", s.origin()));
    r.most = 10;
    assert_eq!(send(&r).expect("sent").body.len(), 10);
}

#[test]
fn a_server_that_never_answers_is_given_up_on() {
    let s = Server::new(|_| std::thread::sleep(Duration::from_secs(20)));
    let start = Instant::now();
    let got = curl_with(&[], SHORT, &std::env::temp_dir()).send(&hurried(format!("{}/", s.origin())));
    assert!(
        matches!(&got, Err(Failure::Unknown(why)) if why.contains("in time")),
        "{got:?}"
    );
    // curl's own limit ends it, before the child would be killed
    assert!(start.elapsed() < Duration::from_secs(4));
}

#[test]
fn a_server_that_closes_half_way_through_a_body_may_have_done_it() {
    let s = Server::answering(b"HTTP/1.1 200 OK\r\nContent-Length: 100\r\n\r\nhalf");
    assert!(matches!(
        send(&get(format!("{}/", s.origin()))),
        Err(Failure::Unknown(_))
    ));
    let s = Server::new(|_| {});
    assert!(matches!(
        send(&get(format!("{}/", s.origin()))),
        Err(Failure::Unknown(_))
    ));
}

#[test]
fn a_connection_or_a_handshake_that_fails_sent_nothing() {
    let port = {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
        listener.local_addr().expect("address").port()
    };
    assert!(matches!(
        send(&get(format!("http://127.0.0.1:{port}/"))),
        Err(Failure::NotSent(_))
    ));
    // a server that answers a TLS hello with plain words
    let plain = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    let port = plain.local_addr().expect("address").port();
    std::thread::spawn(move || {
        for mut stream in plain.incoming().flatten() {
            let _ = std::io::Read::read(&mut stream, &mut [0; 4096]);
            let _ = stream.write_all(OK);
        }
    });
    let got = send(&get(format!("https://127.0.0.1:{port}/")));
    assert!(
        matches!(&got, Err(Failure::NotSent(why)) if why.contains("TLS")),
        "{got:?}"
    );
}

/// A server that has read a write whole and answers with no status line: it arrived, so it may have been done.
#[test]
fn a_reply_with_no_status_line_is_not_told_as_nothing_sent() {
    let s = Server::answering(b"done, thanks\r\n");
    let mut r = get(format!("{}/items", s.origin()));
    r.method = Method::Post;
    r.body = b"item".to_vec();
    let got = send(&r);
    assert!(s.request().starts_with("POST /items"), "it was sent");
    assert!(matches!(got, Err(Failure::Unknown(_))), "{got:?}");
}

#[test]
fn a_header_value_of_non_ascii_space_is_sent_as_written() {
    let s = Server::answering(OK);
    let mut r = get(format!("{}/", s.origin()));
    header(&mut r, "x-v", "\u{a0}");
    header(&mut r, "x-blank", " \t");
    send(&r).expect("sent");
    let sent = s.request();
    assert!(sent.contains("x-v: \u{a0}\r\n"), "{sent:?}");
    assert!(sent.contains("x-blank:\r\n"), "{sent:?}");
}

/// Long values that double in quoting still arrive whole.
#[test]
fn a_long_header_of_quotes_arrives_whole() {
    let s = Server::answering(OK);
    let value = "\\\"".repeat(100_000);
    let mut r = get(format!("{}/x", s.origin()));
    header(&mut r, "x-long", &value);
    header(&mut r, "x-at", "@/etc/hosts;\u{e9}");
    send(&r).expect("sent");
    let sent = s.request();
    assert!(sent.contains(&format!("x-long: {value}\r\n")));
    assert!(sent.contains("x-at: @/etc/hosts;\u{e9}\r\n"));
}

#[test]
fn a_request_past_what_is_sent_is_refused_here() {
    let s = Server::answering(OK);
    let mut r = get(format!("{}/", s.origin()));
    header(&mut r, "X-Long", &"a".repeat(300_000));
    assert_eq!(send(&r), Err(Failure::RequestTooLarge));
    assert_eq!(s.connections(), 0);
}

/// A stand-in for `curl`, a shell script of the test's own.
fn stand_in(dir: &Path, script: &str) -> Vec<(OsString, OsString)> {
    let at = dir.join("curl");
    std::fs::write(&at, format!("#!/bin/sh\n{script}\n")).expect("write");
    std::fs::set_permissions(&at, std::fs::Permissions::from_mode(0o755)).expect("mode");
    vec![(
        OsString::from("PATH"),
        OsString::from(format!("{}:/bin:/usr/bin", dir.display())),
    )]
}

#[test]
fn the_child_is_told_nothing_on_its_command_line_and_little_in_its_environment() {
    let dir = Dir::new();
    let out = dir.0.join("out");
    let out_path = out.display();
    let mut env = stand_in(&dir.0, &format!("echo \"$@\" > {out_path}; env >> {out_path}; exit 7"));
    for (n, v) in [
        ("HOME", "/h"),
        ("https_proxy", "http://p"),
        ("NO_PROXY", "n"),
        ("SSL_CERT_FILE", "/c"),
        ("http_proxy", "http://q"),
        ("SSLKEYLOGFILE", "/k"),
        ("CURL_HOME", "/r"),
        ("WB_KEY", "v4lue-of-a-secret"),
        ("ALL_PROXY", "named-by-the-settings"),
    ] {
        env.push((n.into(), v.into()));
    }
    let c = Curl::new(env, &["ALL_PROXY".to_string()], Limits::default(), dir.0.clone());
    let _ = c.send(&get("http://127.0.0.1:1/".to_string()));
    let said = std::fs::read_to_string(&out).expect("ran");
    let mut lines = said.lines();
    assert_eq!(lines.next(), Some("-q -K -"));
    let mut names: Vec<&str> = lines
        .filter_map(|l| l.split_once('=').map(|(n, _)| n))
        // the shell's own
        .filter(|n| !matches!(*n, "PWD" | "SHLVL" | "_" | "OLDPWD"))
        .collect();
    names.sort_unstable();
    assert_eq!(names, ["HOME", "NO_PROXY", "PATH", "SSL_CERT_FILE", "https_proxy"]);
}

#[test]
fn the_config_asks_curl_for_its_limits_and_puts_the_url_last() {
    let dir = Dir::new();
    let out = dir.0.join("out");
    let env = stand_in(&dir.0, &format!("cat > {}; exit 7", out.display()));
    let mut r = get("https://a.example/".to_string());
    r.most = 123;
    r.time = Duration::from_secs(600);
    let _ = Curl::new(env, &[], Limits::default(), dir.0.clone()).send(&r);
    let config = std::fs::read_to_string(&out).expect("ran");
    for line in [
        "proto = \"=https\"",
        "connect-timeout = \"30\"",
        "max-time = \"600\"",
        "max-filesize = \"123\"",
        "dump-header = \"/dev/stderr\"",
    ] {
        assert!(config.lines().any(|l| l == line), "{line} in {config}");
    }
    assert_eq!(config.lines().last(), Some("url = \"https://a.example/\""));
    assert!(!config.contains("insecure") && !config.contains("location"), "{config}");
}

#[test]
fn a_child_that_writes_past_the_most_is_stopped_whatever_it_was_told() {
    let dir = Dir::new();
    let env = stand_in(&dir.0, "cat > /dev/null; exec cat /dev/zero");
    let mut r = get("http://127.0.0.1:1/".to_string());
    r.most = 1000;
    let start = Instant::now();
    let got = Curl::new(env, &[], Limits::default(), dir.0.clone()).send(&r);
    assert_eq!(got, Err(Failure::TooLarge));
    assert!(start.elapsed() < Duration::from_secs(10));
}

#[test]
#[ignore = "prerelease"]
fn a_child_that_does_not_end_is_stopped() {
    let dir = Dir::new();
    let env = stand_in(&dir.0, "exec sleep 30");
    let c = Curl::new(env, &[], SHORT, dir.0.clone());
    let start = Instant::now();
    let got = c.send(&hurried("http://127.0.0.1:1/".to_string()));
    assert!(matches!(got, Err(Failure::Unknown(_))), "{got:?}");
    assert!(start.elapsed() < Duration::from_secs(15));
}

#[test]
fn no_curl_is_known_before_anything_is_sent() {
    let dir = Dir::new();
    let none = vec![(OsString::from("PATH"), dir.0.clone().into_os_string())];
    let c = Curl::new(none, &[], SHORT, dir.0.clone());
    assert!(!c.present());
    assert!(matches!(
        c.send(&get("http://127.0.0.1:1/".to_string())),
        Err(Failure::NotSent(_))
    ));
    assert!(curl().present());
}

/// As a shell does: a file called `curl` that cannot be run does not hide one that can.
#[test]
fn a_curl_that_cannot_be_run_is_passed_over() {
    let dir = Dir::new();
    std::fs::write(dir.0.join("curl"), "notes").expect("write");
    let path = format!("{}:/usr/bin:/bin", dir.0.display());
    let c = Curl::new(vec![("PATH".into(), path.into())], &[], SHORT, dir.0.clone());
    assert!(c.present());
}

#[test]
fn ps_shows_no_value_of_a_request_in_flight() {
    const KEY: &str = "k3y-in-ps-9f2c7a41d0";
    let listing: Arc<Mutex<String>> = Arc::default();
    let into = listing.clone();
    let s = Server::new(move |stream| {
        let out = std::process::Command::new("ps")
            .args(["-axww", "-E", "-o", "command"])
            .output()
            .expect("ps");
        *into.lock().expect("listing") = String::from_utf8_lossy(&out.stdout).into_owned();
        let _ = stream.write_all(OK);
    });
    let mut r = get(format!("{}/{KEY}", s.origin()));
    header(&mut r, "Authorization", &format!("Bearer {KEY}"));
    send(&r).expect("sent");
    assert!(s.request().contains(&format!("Bearer {KEY}")));
    let listing = listing.lock().expect("listing");
    let curls: Vec<&str> = listing.lines().filter(|l| l.contains("curl -q -K -")).collect();
    assert!(!curls.is_empty(), "no curl listed");
    assert!(curls.iter().all(|l| !l.contains(KEY)), "{curls:?}");
}
