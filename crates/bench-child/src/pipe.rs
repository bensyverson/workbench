//! The parent's end of the pipe: the child process, and its linear memory as bench-lir's codec
//! reaches it. The protocol is `c/child.c`'s: one byte of operation, then little-endian numbers.
//! Writes have no reply, so they ride with the next request; reads are kept in pages until
//! something the child does may change them.

use std::cell::RefCell;
use std::collections::HashMap;
use std::io::{BufReader, BufWriter, Read, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use bench_lir::codec::CodecMem;
use bench_lir::lir::Mem;
use bench_lir::run_block::{self as rb, STATUS_OK};
use bench_lir::session::{Ended, ResidentHost};
use bench_rt::Budget;

use crate::build::Binary;

/// How much of the child's memory one read brings over.
const PAGE: u32 = 1 << 12;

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

struct Pipe {
    child: Arc<Watched>,
    to: BufWriter<ChildStdin>,
    from: BufReader<ChildStdout>,
    timeout: Option<Duration>,
    /// Why the child is no use any more; every later request is refused.
    failed: Option<String>,
    pages: HashMap<u32, Vec<u8>>,
}

impl Pipe {
    fn send(&mut self, bytes: &[u8]) -> Option<()> {
        if self.failed.is_some() {
            return None;
        }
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

    fn request(&mut self, op: u8, words: &[u32]) -> Option<()> {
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

    fn word(&mut self) -> Option<u32> {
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
    fn fetch(&mut self, addr: u32, len: u32) -> Option<Vec<u8>> {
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

    fn read(&mut self, addr: u32, len: u32) -> Option<Vec<u8>> {
        if len == 0 {
            return Some(Vec::new());
        }
        let (page, off) = (addr / PAGE, (addr % PAGE) as usize);
        let end = off + len as usize;
        if end <= PAGE as usize {
            if !self.pages.contains_key(&page) {
                let bytes = self.fetch(page * PAGE, PAGE)?;
                self.pages.insert(page, bytes);
            }
            return self.pages.get(&page)?.get(off..end).map(<[u8]>::to_vec);
        }
        Some(self.fetch(addr, len)?).filter(|b| b.len() == len as usize)
    }

    fn write(&mut self, addr: u32, bytes: &[u8]) -> Option<()> {
        if bytes.is_empty() {
            return Some(());
        }
        let len = u32::try_from(bytes.len()).ok()?;
        let end = addr.checked_add(len)?;
        self.request(b'W', &[addr, len])?;
        self.send(bytes)?;
        for page in addr / PAGE..=(end - 1) / PAGE {
            let Some(kept) = self.pages.get_mut(&page) else {
                continue;
            };
            let base = page * PAGE;
            let (from, to) = (addr.max(base), end.min(base + PAGE));
            match kept.get_mut((from - base) as usize..(to - base) as usize) {
                Some(slot) => slot.copy_from_slice(&bytes[(from - addr) as usize..(to - addr) as usize]),
                None => {
                    self.pages.remove(&page);
                }
            }
        }
        Some(())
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

/// One child process and its memory.
pub(crate) struct ChildMem {
    pipe: RefCell<Pipe>,
}

impl Drop for ChildMem {
    fn drop(&mut self) {
        let child = &self.pipe.get_mut().child;
        child.done.store(true, Ordering::Relaxed);
        child.end();
    }
}

impl ChildMem {
    /// Starts `binary`, waits for its hello and begins a run under the default budget.
    pub fn spawn(binary: &Binary) -> Result<ChildMem, String> {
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
        let mem = ChildMem {
            pipe: RefCell::new(Pipe {
                child,
                to: BufWriter::with_capacity(1 << 16, stdin),
                from: BufReader::with_capacity(1 << 16, stdout),
                timeout: binary.timeout,
                failed: None,
                pages: HashMap::new(),
            }),
        };
        let hello = {
            let mut pipe = mem.pipe.borrow_mut();
            match pipe.byte() {
                Some(b'h') => Ok(()),
                Some(b'e') => Err(pipe.text().unwrap_or_default()),
                _ => Err(pipe
                    .failed
                    .clone()
                    .unwrap_or_else(|| "the child said nothing".to_string())),
            }
        };
        hello?;
        mem.begin(Budget::default()).ok_or_else(|| {
            mem.failure()
                .unwrap_or_else(|| "no room for the program's constants".to_string())
        })?;
        Ok(mem)
    }

    /// Clears the memory and sets `budget` (`bench_begin`).
    pub fn begin(&self, budget: Budget) -> Option<()> {
        let mut pipe = self.pipe.borrow_mut();
        pipe.pages.clear();
        let mut m = vec![b'Z'];
        m.extend(budget.steps.to_le_bytes());
        m.extend(budget.cells.to_le_bytes());
        m.extend(budget.depth.to_le_bytes());
        pipe.send(&m)?;
        (pipe.byte()? == 1).then_some(())
    }

    /// Why the child stopped being of use.
    pub fn failure(&self) -> Option<String> {
        self.pipe.borrow().failed.clone()
    }
}

impl Pipe {
    fn text(&mut self) -> Option<String> {
        // a hash, or a line saying what went wrong
        let n = self.word()?;
        Some(String::from_utf8_lossy(&self.bounded(n, 1 << 12)?).to_string())
    }

    /// Answers the call's blob reads until its status (`None` for an internal error or a lost child).
    fn finish_call(&mut self) -> Option<i32> {
        loop {
            match self.byte()? {
                b'r' => return Some(self.word()? as i32),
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

impl CodecMem for ChildMem {
    fn load(&self, mem: Mem, addr: u32) -> Option<u64> {
        Some(mem.decode(&self.pipe.borrow_mut().read(addr, mem.bytes())?))
    }

    fn store(&mut self, mem: Mem, addr: u32, bits: u64) -> Option<()> {
        let mut bytes = vec![0; mem.bytes() as usize];
        mem.encode(bits, &mut bytes);
        self.pipe.get_mut().write(addr, &bytes)
    }

    fn alloc(&mut self, size: u32) -> Option<u32> {
        let pipe = self.pipe.get_mut();
        pipe.request(b'A', &[size])?;
        pipe.pages.clear();
        pipe.word().filter(|p| *p != 0)
    }

    fn read_bytes(&self, addr: u32, len: u32) -> Option<Vec<u8>> {
        self.pipe.borrow_mut().read(addr, len)
    }

    fn write_bytes(&mut self, addr: u32, bytes: &[u8]) -> Option<()> {
        self.pipe.get_mut().write(addr, bytes)
    }
}

impl ResidentHost for ChildMem {
    fn block(&self) -> u32 {
        bench_lir::region::RUN_BLOCK_AT
    }

    fn call_hook(&mut self, i: usize, args: u32, result: u32) -> Ended {
        let pipe = self.pipe.get_mut();
        if pipe.request(b'C', &[i as u32, args, result]).is_none() {
            return Ended::Internal;
        }
        pipe.pages.clear();
        match pipe.finish_call() {
            Some(s) if (STATUS_OK..=rb::STATUS_TRAPPED).contains(&s) => Ended::Status(s),
            _ => Ended::Internal,
        }
    }

    fn drop_block(&mut self, p: u32, heap: u32) -> Option<()> {
        let pipe = self.pipe.get_mut();
        pipe.request(b'D', &[p, heap])?;
        pipe.pages.clear();
        (pipe.byte()? == 1).then_some(())
    }

    fn chunk(&mut self, min: u32) -> Option<u32> {
        let pipe = self.pipe.get_mut();
        pipe.request(b'K', &[min])?;
        pipe.pages.clear();
        pipe.word().filter(|p| *p != 0)
    }

    /// The region goes with the process: a discarded session makes no more requests.
    fn free_region(&mut self) {}
}
