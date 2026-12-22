//! A local MCP server (bench/HOST.md `[host.live]`): a child process that is written and read a line at a time. The
//! protocol is `wb_host::mcp`'s; here are the process, its pipes and the clock.
//!
//! Nothing here waits on the child but with a limit: one thread writes to it and one reads from it, and neither is
//! joined.

use crate::process;
use std::collections::{BTreeMap, VecDeque};
use std::ffi::{OsStr, OsString};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender};
use std::time::{Duration, Instant};
use wb_base::Value;
use wb_host::caller::{Listing, Reply};
use wb_host::live::LATE;
use wb_host::mcp::{Came, Echoes, Limits, MOST_REPLY, OpenError, Opened, Opening, Server, Step, Talk};
use wb_host::secrets::{Secrets, row_variable};
use wb_host::tool::ToolEffect;

/// The variables a server is given beside the proxy's, the certificates' and its row's.
const PASSED: [&str; 9] = [
    "PATH", "HOME", "USER", "LOGNAME", "SHELL", "TERM", "LANG", "LC_ALL", "TMPDIR",
];

/// Whether every server is given the variable `name`, where this process has it, whatever any row says.
pub fn every_server_is_given(name: &str) -> bool {
    PASSED.contains(&name) || process::PROXY_AND_CERTIFICATES.contains(&name)
}

/// What a variable of a row may hold, as a secret may (`[host.secret]`).
const VALUE_BYTES: std::ops::RangeInclusive<usize> = 8..=8192;

/// How often a quiet child is looked at.
const TICK: Duration = Duration::from_millis(20);

/// How long the lines of a child that has exited are still read for.
const DRAIN: Duration = Duration::from_millis(100);

/// The most lines looked through before a call.
const MOST_STALE: usize = 8;

/// What a settings row says of a local server, and what it is started with.
pub struct Spawn<'a> {
    pub name: &'a str,
    /// The program, an absolute path or a bare name, and its arguments. No shell reads them.
    pub command: &'a [String],
    /// The row's variables and their values, each a secret.
    pub env: &'a [(String, String)],
    /// This process's environment, of which the child gets only what is named.
    pub vars: Vec<(OsString, OsString)>,
    /// Variables of `vars` never passed: those that hold secrets.
    pub withheld: &'a [String],
    /// The secrets the run holds, searched for in every answer beside the values of `env`.
    pub secrets: Secrets,
    pub limits: Limits,
}

enum Event {
    Line(Vec<u8>),
    TooLong,
    Eof,
}

fn read(stdout: ChildStdout, lines: SyncSender<Event>) {
    let mut stdout = BufReader::new(stdout);
    loop {
        let mut line = Vec::new();
        // the line, its `\r\n`
        let most = MOST_REPLY as u64 + 2;
        let read = (&mut stdout).take(most).read_until(b'\n', &mut line);
        if !matches!(read, Ok(1..)) {
            let _ = lines.send(Event::Eof);
            return;
        }
        if line.last() == Some(&b'\n') {
            line.pop();
        }
        if line.last() == Some(&b'\r') {
            line.pop();
        }
        if line.len() > MOST_REPLY {
            let _ = lines.send(Event::TooLong);
            return;
        }
        if lines.send(Event::Line(line)).is_err() {
            return;
        }
    }
}

fn write(mut stdin: ChildStdin, lines: Receiver<String>) {
    for mut line in lines {
        line.push('\n');
        if stdin.write_all(line.as_bytes()).and_then(|()| stdin.flush()).is_err() {
            return;
        }
    }
}

/// How the child is started, again if need be.
struct Start {
    program: PathBuf,
    arguments: Vec<String>,
    env: Vec<(OsString, OsString)>,
    home: PathBuf,
    end: Duration,
}

impl Start {
    fn process(&self) -> Option<Process> {
        let mut command = Command::new(&self.program);
        command
            .args(&self.arguments)
            .env_clear()
            .envs(self.env.iter().map(|(n, v)| (n, v)))
            .current_dir(&self.home)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        let child = command.spawn().ok()?;
        let mut process = Process {
            child,
            writer: None,
            lines: None,
            pending: VecDeque::new(),
            end: self.end,
        };
        let (stdin, stdout) = (process.child.stdin.take()?, process.child.stdout.take()?);
        let (writer, written) = mpsc::sync_channel(16);
        let (read_to, lines) = mpsc::sync_channel(4);
        std::thread::Builder::new().spawn(move || write(stdin, written)).ok()?;
        std::thread::Builder::new().spawn(move || read(stdout, read_to)).ok()?;
        process.writer = Some(writer);
        process.lines = Some(lines);
        Some(process)
    }
}

/// A running child. Dropping it ends it.
struct Process {
    child: Child,
    writer: Option<SyncSender<String>>,
    lines: Option<Receiver<Event>>,
    /// Lines that came between calls.
    pending: VecDeque<Event>,
    end: Duration,
}

impl Process {
    /// Queues `line`, never waiting. `false`: it will not be written.
    fn send(&self, line: String) -> bool {
        self.writer.as_ref().is_some_and(|w| w.try_send(line).is_ok())
    }

    fn exited(&mut self) -> bool {
        !matches!(self.child.try_wait(), Ok(None))
    }

    /// Whether it is seen to have ended since it was last spoken to.
    fn has_ended(&mut self) -> bool {
        if self.exited() {
            return true;
        }
        let Some(lines) = &self.lines else { return true };
        let room = MOST_STALE.saturating_sub(self.pending.len());
        self.pending.extend(lines.try_iter().take(room));
        self.pending.iter().any(|e| !matches!(e, Event::Line(_)))
    }

    /// The next event before `until`; `None` where none came.
    fn next(&mut self, until: Instant) -> Option<Event> {
        if let Some(event) = self.pending.pop_front() {
            return Some(event);
        }
        let Some(lines) = &self.lines else {
            return Some(Event::Eof);
        };
        match lines.recv_timeout(until.saturating_duration_since(Instant::now())) {
            Ok(event) => Some(event),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => Some(Event::Eof),
        }
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        // its stdin is closed once what is queued is written, and its stdout once the reader has a line to give
        self.writer = None;
        self.lines = None;
        process::wait(&mut self.child, Instant::now() + self.end, &AtomicBool::new(false));
    }
}

/// Feeds `talk` what the child says and the clock, until it is done or `deadline` has passed and it has no more to
/// say. The flag says whether the child is past use. `slot` is `None` once no child runs.
fn converse<T: Talk>(
    slot: &mut Option<Process>,
    start: &Start,
    talk: &mut T,
    deadline: Instant,
    mut probe: Option<Instant>,
) -> (Option<T::Done>, bool) {
    let mut exited: Option<Instant> = None;
    let mut over = false;
    loop {
        let now = Instant::now();
        let event;
        let came = if now >= deadline {
            Came::Late
        } else if probe.is_some_and(|at| now >= at) {
            probe = None;
            Came::ProbeOver
        } else {
            let until = probe.map_or(deadline, |at| at.min(deadline)).min(now + TICK);
            event = match slot {
                Some(process) => process.next(until),
                None => Some(Event::Eof),
            };
            match &event {
                Some(Event::Line(line)) => Came::Line(line),
                Some(Event::TooLong) => Came::TooLong,
                Some(Event::Eof) => Came::Ended,
                // a child that exited and left its stdout to a child of its own never ends it
                None if slot.as_mut().is_some_and(Process::exited) => {
                    match exited.get_or_insert(now).elapsed() < DRAIN {
                        true => continue,
                        false => Came::Ended,
                    }
                }
                None => continue,
            }
        };
        let late = matches!(came, Came::Late);
        over |= matches!(came, Came::TooLong | Came::Ended);
        for step in talk.feed(came) {
            match step {
                Step::Send(line) => {
                    if let Some(process) = slot {
                        process.send(line);
                    }
                }
                Step::Restart => {
                    *slot = None;
                    *slot = start.process();
                    exited = None;
                    over = false;
                }
                Step::Done(done) => return (Some(done), over),
            }
        }
        if late {
            return (None, over);
        }
    }
}

fn is_variable(name: &str) -> bool {
    let plain = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    name.bytes().next().is_some_and(|b| !b.is_ascii_digit()) && name.bytes().all(plain)
}

/// The environment of a server's child: what is named of `vars`, `PATH`'s absolute folders alone, and the row's.
fn environment(spawn: &Spawn) -> Result<BTreeMap<OsString, OsString>, String> {
    let mut vars: BTreeMap<OsString, OsString> = spawn.vars.iter().cloned().collect();
    if let Some(path) = vars.get_mut(OsStr::new("PATH")) {
        let absolute = std::env::split_paths(path).filter(|folder| folder.is_absolute());
        *path = std::env::join_paths(absolute).unwrap_or_default();
    }
    let mut out: BTreeMap<OsString, OsString> = process::environment(vars, &PASSED, spawn.withheld)
        .into_iter()
        .collect();
    for (at, (name, value)) in spawn.env.iter().enumerate() {
        if !is_variable(name) {
            return Err("`env` names environment variables (letters, digits and `_`)".to_string());
        }
        if !VALUE_BYTES.contains(&value.len()) || !value.bytes().all(|b| b.is_ascii_graphic()) {
            let which = row_variable(at, name);
            return Err(format!(
                "{which} is not set to a value of {} to {} visible ASCII characters",
                VALUE_BYTES.start(),
                VALUE_BYTES.end()
            ));
        }
        out.insert(name.into(), value.into());
    }
    Ok(out)
}

fn start_of(spawn: &Spawn) -> Result<Start, OpenError> {
    let name = spawn.name;
    let why = |why: &str| format!("the server `{name}`: {why}");
    let binds = |said: &str| OpenError::Binds(why(said));
    let Some((program, arguments)) = spawn.command.split_first().filter(|(p, _)| !p.is_empty()) else {
        return Err(binds("its `command` names no program"));
    };
    let env = environment(spawn).map_err(|e| binds(&e))?;
    let home = env.get(OsStr::new("HOME")).map(PathBuf::from);
    let Some(home) = home.filter(|h| h.is_absolute()) else {
        return Err(binds("there is no home folder to start it in (`HOME`)"));
    };
    let path = Path::new(program);
    let program = if path.is_absolute() {
        path.to_path_buf()
    } else if program.contains(std::path::is_separator) {
        return Err(binds(
            "its program is an absolute path or a bare name, never a relative path",
        ));
    } else {
        let folders = env.get(OsStr::new("PATH"));
        folders
            .and_then(|folders| process::find(program, folders))
            .ok_or_else(|| OpenError::Server(why("its program is in no absolute folder of `PATH`")))?
    };
    Ok(Start {
        program,
        arguments: arguments.to_vec(),
        env: env.into_iter().collect(),
        home,
        end: spawn.limits.end,
    })
}

/// A local server that has listed its tools. Dropping it ends the child.
pub struct Local {
    process: Option<Process>,
    start: Start,
    opened: Opened,
    echoes: Echoes,
    limits: Limits,
}

impl Local {
    /// Starts the server and lists its tools, within `limits.start`.
    pub fn open(spawn: Spawn) -> Result<Local, OpenError> {
        let start = start_of(&spawn)?;
        let limits = spawn.limits;
        let values = spawn.env.iter().map(|(_, value)| value.clone()).collect();
        let echoes = Echoes::new(spawn.secrets, values);
        let by_hand = |why: String| OpenError::Server(format!("{why}; run its command by hand to see why"));
        let unstarted = || by_hand(format!("the server `{}`: it could not be started", spawn.name));
        let mut process = Some(start.process().ok_or_else(unstarted)?);
        let now = Instant::now();
        let (mut opening, first) = Opening::new(spawn.name, &echoes);
        if let Some(process) = &process {
            process.send(first);
        }
        let probe = Some(now + limits.probe);
        let (end, over) = converse(&mut process, &start, &mut opening, now + limits.start, probe);
        let opened = match end {
            Some(Ok(opened)) => opened,
            Some(Err(OpenError::Server(why))) => return Err(by_hand(why)),
            Some(Err(binds)) => return Err(binds),
            None => return Err(unstarted()),
        };
        // one that listed its tools and ended is not called
        if over {
            process = None;
        }
        Ok(Local {
            process,
            start,
            opened,
            echoes,
            limits,
        })
    }
}

impl Server for Local {
    fn listing(&self, tool: &str) -> Option<Listing> {
        self.opened.listing(tool)
    }

    fn names(&self) -> Vec<&str> {
        self.opened.names()
    }

    fn call(&mut self, request: &Value, effect: ToolEffect) -> Reply {
        if self.process.as_mut().is_none_or(Process::has_ended) {
            self.process = None;
            return Opened::ended();
        }
        let (mut call, line) = match self.opened.call(request, effect, &self.echoes) {
            Ok(call) => call,
            Err(reply) => return reply,
        };
        let deadline = Instant::now() + self.limits.call;
        if !self.process.as_ref().is_some_and(|p| p.send(line)) {
            return Reply::Failed("the server is not reading what it is sent; nothing was sent".to_string());
        }
        let (reply, over) = converse(&mut self.process, &self.start, &mut call, deadline, None);
        if over {
            self.process = None;
        }
        // a call says its outcome once it is told the time is past
        reply.unwrap_or_else(|| Reply::Failed(format!("{LATE}; it may have been done")))
    }
}
