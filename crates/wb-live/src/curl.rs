//! The system's `curl` as the transport (bench/HOST.md `[host.live]`): run as `curl -q -K -`, so that no file of the
//! person's configures it and no value is in its command line.

use crate::head;
use std::ffi::{OsStr, OsString};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};
use wb_host::live::{Failure, Method, Request, Response, Transport};

/// The variables the child is given, and no other.
const PASSED: [&str; 11] = [
    "PATH",
    "HOME",
    "https_proxy",
    "HTTPS_PROXY",
    "all_proxy",
    "ALL_PROXY",
    "no_proxy",
    "NO_PROXY",
    "SSL_CERT_FILE",
    "SSL_CERT_DIR",
    "CURL_CA_BUNDLE",
];

/// The most bytes of a request's URL and headers. `curl` refuses a config line near a megabyte.
const MOST_ASKED: usize = 256 * 1024;

/// The most bytes of response headers read.
const MOST_HEAD: u64 = 1024 * 1024;

/// How long past its own limit a child is left to end.
const GRACE: Duration = Duration::from_secs(5);

/// How long the pipes of an ended child are read for.
const DRAIN: Duration = Duration::from_secs(2);

#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// To connect.
    pub connect: Duration,
    /// For the whole request.
    pub total: Duration,
}

impl Default for Limits {
    fn default() -> Limits {
        Limits {
            connect: Duration::from_secs(30),
            total: Duration::from_secs(120),
        }
    }
}

/// The `curl` of the first absolute entry of `path` that has one. A relative or an empty entry names the folder `wb`
/// runs in, whose files are not the person's.
fn find(path: &OsStr) -> Option<PathBuf> {
    let runs = |file: &PathBuf| {
        let Ok(meta) = std::fs::metadata(file) else {
            return false;
        };
        #[cfg(unix)]
        if std::os::unix::fs::PermissionsExt::mode(&meta.permissions()) & 0o111 == 0 {
            return false;
        }
        meta.is_file()
    };
    std::env::split_paths(path)
        .filter(|folder| folder.is_absolute())
        .map(|folder| folder.join(format!("curl{}", std::env::consts::EXE_SUFFIX)))
        .find(runs)
}

pub struct Curl {
    /// Found once, and run by its whole path.
    program: Option<PathBuf>,
    env: Vec<(OsString, OsString)>,
    limits: Limits,
    /// Where a request's body is written, in a folder of its own.
    scratch: PathBuf,
}

/// The folder a body is written in, removed with its file.
struct Folder(PathBuf);

impl Folder {
    fn new(within: &Path) -> std::io::Result<Folder> {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        loop {
            let n = NEXT.fetch_add(1, Ordering::Relaxed);
            let path = within.join(format!(".wb-live-{}-{n}", std::process::id()));
            #[cfg_attr(not(unix), allow(unused_mut))]
            let mut builder = std::fs::DirBuilder::new();
            #[cfg(unix)]
            std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
            match builder.create(&path) {
                Ok(()) => return Ok(Folder(path)),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(e) => return Err(e),
            }
        }
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// `text` as a quoted value of a config.
fn quoted(text: &str, out: &mut String) {
    out.push('"');
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\u{b}' => out.push_str("\\v"),
            c => out.push(c),
        }
    }
    out.push('"');
}

fn line(config: &mut String, option: &str, value: &str) {
    config.push_str(option);
    config.push_str(" = ");
    quoted(value, config);
    config.push('\n');
}

impl Curl {
    /// `vars` is this process's environment, of which the child gets only what `curl` needs; never a variable
    /// `withheld` names (one that holds a secret).
    pub fn new(
        vars: impl IntoIterator<Item = (OsString, OsString)>,
        withheld: &[String],
        limits: Limits,
        scratch: PathBuf,
    ) -> Curl {
        let env: Vec<(OsString, OsString)> = vars
            .into_iter()
            .filter(|(name, _)| {
                name.to_str()
                    .is_some_and(|n| PASSED.contains(&n) && !withheld.iter().any(|w| w == n))
            })
            .collect();
        let program = env.iter().find(|(n, _)| n == "PATH").and_then(|(_, path)| find(path));
        Curl {
            program,
            env,
            limits,
            scratch,
        }
    }

    fn command(&self) -> Option<Command> {
        let mut c = Command::new(self.program.as_ref()?);
        c.env_clear().envs(self.env.iter().map(|(n, v)| (n, v))).arg("-q");
        Some(c)
    }

    /// Whether there is a `curl` to run.
    pub fn present(&self) -> bool {
        let Some(mut c) = self.command() else {
            return false;
        };
        c.arg("--version")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        c.status().is_ok_and(|s| s.success())
    }

    /// The config of `request`. `url` is last: a config read only in part asks nothing.
    fn config(&self, request: &Request, body: Option<&Path>) -> Result<String, Failure> {
        let asked: usize = request.url.len()
            + request
                .headers
                .iter()
                .map(|(n, v)| n.len() + v.len() + 4)
                .sum::<usize>();
        if asked > MOST_ASKED {
            return Err(Failure::RequestTooLarge);
        }
        let plain = request.url.starts_with("http://");
        let mut c = String::from("silent\ngloboff\npath-as-is\n");
        line(&mut c, "proto", if plain { "=http" } else { "=https" });
        // `http` is for this machine alone: a proxy would be sent the whole request
        if plain {
            line(&mut c, "noproxy", "*");
        }
        let seconds = |d: Duration| format!("{}", d.as_secs_f64());
        line(&mut c, "connect-timeout", &seconds(self.limits.connect));
        line(&mut c, "max-time", &seconds(self.limits.total));
        line(&mut c, "dump-header", "/dev/stderr");
        if request.method == Method::Head {
            // no `max-filesize`: it would refuse the length a HEAD only tells
            c.push_str("head\n");
        } else {
            line(&mut c, "max-filesize", &request.most.to_string());
            if request.method != Method::Get {
                line(&mut c, "request", request.method.name());
            }
        }
        let has = |name: &str| request.headers.iter().any(|(n, _)| n.eq_ignore_ascii_case(name));
        for (name, value) in &request.headers {
            // `name:` would remove a header, and `name;` sends it empty. Only HTTP's own blanks: a value of other
            // spaces is sent as written
            let header = if value.trim_matches([' ', '\t']).is_empty() {
                format!("{name};")
            } else {
                format!("{name}: {value}")
            };
            line(&mut c, "header", &header);
        }
        // what curl would add of its own
        if !has("content-type") {
            line(&mut c, "header", "Content-Type:");
        }
        line(&mut c, "header", "Expect:");
        match body {
            Some(path) => {
                let path = path.to_str().ok_or_else(no_folder)?;
                line(&mut c, "data-binary", &format!("@{path}"));
            }
            None if matches!(request.method, Method::Post | Method::Put | Method::Patch) => {
                line(&mut c, "data-binary", "");
            }
            None => {}
        }
        line(&mut c, "url", &request.url);
        Ok(c)
    }
}

fn no_folder() -> Failure {
    Failure::NotSent("the request's body could not be written to a temporary folder".to_string())
}

/// Reads `from` on a thread, at most `most` bytes and one more, which sets `over`.
fn drain(from: impl Read + Send + 'static, most: u64, over: Arc<AtomicBool>) -> mpsc::Receiver<Vec<u8>> {
    let (send, receive) = mpsc::channel();
    std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = from.take(most.saturating_add(1)).read_to_end(&mut bytes);
        if bytes.len() as u64 > most {
            over.store(true, Ordering::Relaxed);
        }
        let _ = send.send(bytes);
    });
    receive
}

/// Waits for `child`, ending it at `deadline` or when `over` is set. `None`: it was ended here.
fn wait(child: &mut Child, deadline: Instant, over: &AtomicBool) -> Option<ExitStatus> {
    let mut pause = Duration::from_micros(200);
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Some(status),
            Ok(None) if !over.load(Ordering::Relaxed) && Instant::now() < deadline => {
                std::thread::sleep(pause);
                pause = (pause * 2).min(Duration::from_millis(10));
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
}

/// What an exit code says, in the kit's words: nothing `curl` prints is repeated.
fn failure(code: Option<i32>) -> Failure {
    let not_sent = |why: &str| Failure::NotSent(why.to_string());
    let unknown = |why: &str| Failure::Unknown(why.to_string());
    match code {
        // a reply with no status line, after the request left
        Some(1) => unknown("the reply was not HTTP"),
        Some(5) => not_sent("the proxy was not found"),
        Some(6) => not_sent("the host was not found"),
        Some(7) => not_sent("the connection failed"),
        Some(35) => not_sent("the TLS handshake failed"),
        Some(60) => not_sent("the server's certificate was not accepted"),
        Some(63) => Failure::TooLarge,
        Some(18) => unknown("the reply broke off"),
        Some(28) => unknown("no answer in time"),
        Some(52) => unknown("the reply was empty"),
        Some(55 | 56) => unknown("the connection broke"),
        Some(n) => Failure::Unknown(format!("curl ended with exit code {n}")),
        None => unknown("no answer in time"),
    }
}

impl Transport for Curl {
    fn send(&self, request: &Request) -> Result<Response, Failure> {
        // here, as curl's exit code for it (1) says the same of a reply
        if !["https://", "http://"].iter().any(|s| request.url.starts_with(s)) {
            return Err(Failure::NotSent(
                "the URL's scheme is not one that is asked".to_string(),
            ));
        }
        let folder = match request.body.is_empty() {
            true => None,
            false => {
                let folder = Folder::new(&self.scratch).map_err(|_| no_folder())?;
                std::fs::write(folder.0.join("body"), &request.body).map_err(|_| no_folder())?;
                Some(folder)
            }
        };
        let body = folder.as_ref().map(|f| f.0.join("body"));
        let config = self.config(request, body.as_deref())?;
        let unstarted = || Failure::NotSent("curl could not be started".to_string());
        let mut command = self.command().ok_or_else(unstarted)?;
        command
            .args(["-K", "-"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = command.spawn().map_err(|_| unstarted())?;
        let (Some(mut stdin), Some(stdout), Some(stderr)) =
            (child.stdin.take(), child.stdout.take(), child.stderr.take())
        else {
            let _ = child.kill();
            let _ = child.wait();
            return Err(unstarted());
        };
        // the headers come on stderr and the body on stdout: neither is written to a file
        let over = Arc::new(AtomicBool::new(false));
        let head = request.method == Method::Head;
        // a HEAD's stdout is its headers again
        let most = if head { MOST_HEAD } else { request.most };
        let out = drain(stdout, most, over.clone());
        let dumped = drain(stderr, MOST_HEAD, over.clone());
        std::thread::spawn(move || {
            let _ = stdin.write_all(config.as_bytes());
        });
        let status = wait(&mut child, Instant::now() + self.limits.total + GRACE, &over);
        let out = out.recv_timeout(DRAIN);
        let dumped = dumped.recv_timeout(DRAIN);
        if over.load(Ordering::Relaxed) {
            return Err(Failure::TooLarge);
        }
        match status {
            Some(status) if status.success() => {}
            Some(status) => return Err(failure(status.code())),
            None => return Err(failure(None)),
        }
        let unread = || Failure::Unknown("the reply could not be read".to_string());
        let (out, dumped) = (out.map_err(|_| unread())?, dumped.map_err(|_| unread())?);
        let (status, headers) = head::parse(&dumped).ok_or_else(unread)?;
        Ok(Response {
            status,
            headers,
            head: dumped,
            body: if head { Vec::new() } else { out },
        })
    }
}
