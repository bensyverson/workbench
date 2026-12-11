//! The parent's end of the pipe: the child process, and what is said to it. The protocol is
//! `c/child.c`'s: one byte of operation, then little-endian numbers. Only some requests are
//! answered; the rest are buffered here and ride with the next one that is.

use std::io::{BufReader, BufWriter, Read, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use bench_rt::Budget;

use crate::build::Binary;
use crate::cache::PAGE;

/// The most bytes of adjoining writes held to be sent as one.
const HELD_WRITE: usize = 1 << 15;

/// How often the watchdog looks for a child that has not answered, and gives the host's heartbeat
/// (which may cancel the run).
const BEAT_EVERY: Duration = Duration::from_millis(50);

/// The child, shared with its watchdog. A wait for an answer is a plain blocking read (a thread
/// between the pipe and the reader would add its wake-up to every round trip), so the watchdog
/// ends one that goes on too long by killing the child.
struct Watched {
    proc: Mutex<Child>,
    /// Milliseconds after `born` by which the child must answer; 0 while nothing is asked of it.
    due: AtomicU64,
    born: Instant,
    timed_out: AtomicBool,
    done: AtomicBool,
}

impl Watched {
    fn proc(&self) -> MutexGuard<'_, Child> {
        self.proc.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn watch(&self) {
        while !self.done.load(Ordering::Relaxed) {
            std::thread::park_timeout(BEAT_EVERY);
            let due = self.due.load(Ordering::Relaxed);
            if due == 0 {
                continue;
            }
            bench_rt::beat();
            if self.born.elapsed().as_millis() as u64 >= due {
                self.timed_out.store(true, Ordering::Relaxed);
                let _ = self.proc().kill();
            }
        }
    }

    fn end(&self) {
        let mut proc = self.proc();
        let _ = proc.kill();
        let _ = proc.wait();
    }
}

pub(crate) struct Pipe {
    child: Arc<Watched>,
    to: BufWriter<ChildStdin>,
    from: BufReader<ChildStdout>,
    timeout: Option<Duration>,
    trips: Arc<AtomicU64>,
    /// Whether something has been sent since the last answer was read.
    asked: bool,
    /// Why the child is no use any more; every later request is refused.
    failed: Option<String>,
    /// The address and bytes of a write not yet sent.
    pending: (u32, Vec<u8>),
}

impl Pipe {
    fn send(&mut self, bytes: &[u8]) -> Option<()> {
        if self.failed.is_some() {
            return None;
        }
        self.asked = true;
        // a write past the buffer waits on the child to read
        self.arm();
        let wrote = self.to.write_all(bytes);
        self.child.due.store(0, Ordering::Relaxed);
        if wrote.is_err() {
            self.lost();
            return None;
        }
        Some(())
    }

    /// Gives the watchdog the time by which the child must have done what is asked of it.
    fn arm(&self) {
        let due = match self.timeout {
            Some(limit) => (self.child.born.elapsed() + limit).as_millis() as u64,
            None => u64::MAX,
        };
        self.child.due.store(due.max(1), Ordering::Relaxed);
    }

    /// Sends the write held back.
    fn put_pending(&mut self) -> Option<()> {
        if self.pending.1.is_empty() {
            return Some(());
        }
        let (at, bytes) = std::mem::take(&mut self.pending);
        let mut head = vec![b'W'];
        head.extend(at.to_le_bytes());
        head.extend((bytes.len() as u32).to_le_bytes());
        self.send(&head)?;
        self.send(&bytes)
    }

    /// Requests with no answer, already made.
    pub fn deferred(&mut self, requests: &[u8]) -> Option<()> {
        self.put_pending()?;
        self.send(requests)
    }

    /// Writes `bytes` at `addr` (no answer). A list is written an item at a time, so a write is
    /// held for those that follow it in memory to join.
    pub fn write(&mut self, addr: u32, bytes: &[u8]) -> Option<()> {
        if self.failed.is_some() {
            return None;
        }
        let (at, held) = &self.pending;
        if held.is_empty() || at.checked_add(held.len() as u32) != Some(addr) || held.len() >= HELD_WRITE {
            self.put_pending()?;
            self.pending.0 = addr;
        }
        self.pending.1.extend_from_slice(bytes);
        Some(())
    }

    pub fn request(&mut self, op: u8, words: &[u32]) -> Option<()> {
        self.put_pending()?;
        let mut m = vec![op];
        words.iter().for_each(|w| m.extend(w.to_le_bytes()));
        self.send(&m)
    }

    fn take(&mut self, n: usize) -> Option<Vec<u8>> {
        if self.failed.is_some() {
            return None;
        }
        self.arm();
        if self.to.flush().is_err() {
            self.child.due.store(0, Ordering::Relaxed);
            self.lost();
            return None;
        }
        // the first answer read since something was asked is a wait on the child
        if std::mem::take(&mut self.asked) {
            self.trips.fetch_add(1, Ordering::Relaxed);
        }
        let mut out = vec![0; n];
        let read = self.from.read_exact(&mut out);
        self.child.due.store(0, Ordering::Relaxed);
        if read.is_err() {
            self.lost();
            return None;
        }
        Some(out)
    }

    fn byte(&mut self) -> Option<u8> {
        self.take(1)?.first().copied()
    }

    pub fn word(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }

    /// The pipe broke: says how the child ended.
    fn lost(&mut self) {
        if self.child.timed_out.load(Ordering::Relaxed) {
            self.child.end();
            self.failed.get_or_insert(format!(
                "the C engine's child process did not answer in {:?} and was killed (the limit is WB_C_TIMEOUT, \
                 in seconds; 0 for no limit)",
                self.timeout.unwrap_or_default()
            ));
            return;
        }
        // its pipes close a moment before it can be reaped
        let since = Instant::now();
        let mut status = self.child.proc().try_wait().ok().flatten();
        while status.is_none() && since.elapsed() < Duration::from_secs(2) {
            std::thread::sleep(Duration::from_millis(1));
            status = self.child.proc().try_wait().ok().flatten();
        }
        if status.is_none() {
            self.child.end();
        }
        self.failed.get_or_insert_with(|| match status {
            Some(s) => format!("the C engine's child process crashed ({})", ended(s)),
            None => "the C engine's child process closed its pipe and was killed".to_string(),
        });
    }

    /// The `len` bytes at `addr`, if the child's memory reaches that far.
    pub fn fetch(&mut self, addr: u32, len: u32) -> Option<Vec<u8>> {
        self.request(b'R', &[addr, len])?;
        let n = self.word()?;
        self.bounded(n, len)
    }

    /// `n` bytes the child said it would send, which can be no more than `most`.
    fn bounded(&mut self, n: u32, most: u32) -> Option<Vec<u8>> {
        if n > most {
            self.failed = Some("the C engine's child process answered out of turn".to_string());
            return None;
        }
        self.take(n as usize)
    }
}

#[cfg(unix)]
fn ended(s: ExitStatus) -> String {
    use std::os::unix::process::ExitStatusExt;
    match s.signal() {
        Some(n) => format!("signal {n}"),
        None => format!("exit code {}", s.code().unwrap_or(-1)),
    }
}

#[cfg(not(unix))]
fn ended(s: ExitStatus) -> String {
    format!("exit code {}", s.code().unwrap_or(-1))
}

impl Drop for Pipe {
    fn drop(&mut self) {
        self.child.done.store(true, Ordering::Relaxed);
        self.child.end();
    }
}

impl Pipe {
    /// Starts `binary` and waits for its hello.
    pub fn spawn(binary: &Binary) -> Result<Pipe, String> {
        let mut proc = Command::new(&binary.exe)
            // the child leaves when this process is no longer its parent
            .arg(std::process::id().to_string())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|e| format!("cannot start the compiled program: {e}"))?;
        let (Some(stdin), Some(stdout)) = (proc.stdin.take(), proc.stdout.take()) else {
            let _ = proc.kill();
            return Err("the child has no pipes".to_string());
        };
        let child = Arc::new(Watched {
            proc: Mutex::new(proc),
            due: AtomicU64::new(0),
            born: Instant::now(),
            timed_out: AtomicBool::new(false),
            done: AtomicBool::new(false),
        });
        let watched = child.clone();
        std::thread::spawn(move || watched.watch());
        let mut pipe = Pipe {
            child,
            to: BufWriter::with_capacity(1 << 16, stdin),
            from: BufReader::with_capacity(1 << 16, stdout),
            timeout: binary.timeout,
            trips: binary.trips.clone(),
            asked: false,
            failed: None,
            pending: (0, Vec::new()),
        };
        match pipe.byte() {
            Some(b'h') => Ok(pipe),
            Some(b'e') => Err(pipe.text().unwrap_or_default()),
            _ => Err(pipe
                .failed
                .clone()
                .unwrap_or_else(|| "the child said nothing".to_string())),
        }
    }

    /// Why the child stopped being of use.
    pub fn failure(&self) -> Option<String> {
        self.failed.clone()
    }

    /// `bench_begin`, which clears the memory.
    pub fn begin(&mut self, budget: Budget) -> Option<()> {
        self.put_pending()?;
        let mut m = vec![b'Z'];
        m.extend(budget.steps.to_le_bytes());
        m.extend(budget.cells.to_le_bytes());
        m.extend(budget.depth.to_le_bytes());
        self.send(&m)?;
        (self.byte()? == 1).then_some(())
    }

    fn text(&mut self) -> Option<String> {
        // a hash, or a line saying what went wrong
        let n = self.word()?;
        Some(String::from_utf8_lossy(&self.bounded(n, 1 << 12)?).to_string())
    }

    /// Answers the call's blob reads until its status (`None` for an internal error or a lost child),
    /// then gives `take_in` each of the `pages` asked for with it.
    pub fn finish_call(&mut self, pages: &[u32], mut take_in: impl FnMut(u32, Vec<u8>)) -> Option<i32> {
        loop {
            match self.byte()? {
                b'r' => {
                    let status = self.word()? as i32;
                    for page in pages {
                        let n = self.word()?;
                        let bytes = self.bounded(n, PAGE)?;
                        take_in(*page, bytes);
                    }
                    return Some(status);
                }
                b'S' => {
                    let hash = self.text()?;
                    let size = bench_rt::blob::size(&hash).map_or(-1, |n| n as i32);
                    self.send(&size.to_le_bytes())?;
                }
                b'B' => {
                    let hash = self.text()?;
                    let (from, n) = (self.word()?, self.word()?);
                    let mut bytes = bench_rt::blob::read(&hash, i64::from(from), i64::from(n)).unwrap_or_default();
                    bytes.truncate(n as usize);
                    self.send(&(bytes.len() as u32).to_le_bytes())?;
                    self.send(&bytes)?;
                }
                b'i' => {
                    let why = self.text()?;
                    self.failed = Some(format!("the C engine's child process met an internal error: {why}"));
                    return None;
                }
                _ => {
                    self.failed = Some("the C engine's child process answered out of turn".to_string());
                    return None;
                }
            }
        }
    }
}
