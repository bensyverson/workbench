//! Finding a C compiler, checking that it means C11 as bench-c needs, and building a unit into a
//! binary cached by its text and the compiler.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use bench_c::{Emitted, Options};
use bench_lir::lir;

use crate::mem::ChildMem;

#[cfg(test)]
mod tests;

/// `-O1` is as fast as `-O2` on a run's code and compiles in two thirds of the time (the spike).
const FLAGS: &[&str] = &[
    "-std=c11",
    "-O1",
    "-ffp-contract=off",
    "-w",
    "-pthread",
    "-D_DEFAULT_SOURCE",
];

/// The stack of the child's Program thread. The interpreter's frame ceiling allows `MAX_FRAMES`
/// (2^18) frames holding `MAX_STACK_WORDS` (2^25) locals; at 8 bytes a local and under 1 KiB of
/// other things a frame that is below 512 MiB. The pages are reserved, not committed.
const STACK_BYTES: u64 = 512 << 20;

/// How long a call may go without an answer before the child counts as hung. A Program's step is
/// bounded by its step budget, far inside this.
const DEFAULT_TIMEOUT: Duration = Duration::from_secs(60);

/// How long one run of the compiler may take: far past any unit's build, and short of forever.
const COMPILE_LIMIT: Duration = Duration::from_secs(300);

/// Why something the engine needs could not be made.
enum Fail {
    /// The machine's setting (the cache, `WB_C_TIMEOUT`): no other compiler would do better.
    Setup(String),
    /// This compiler.
    Compiler(String),
}

impl Fail {
    fn why(self) -> String {
        match self {
            Fail::Setup(w) | Fail::Compiler(w) => w,
        }
    }
}

/// The commands tried, in order, when `WB_CC` names none.
const CANDIDATES: &[&str] = &["cc", "clang", "gcc"];

/// A fault built into the child, so a test can watch the parent report it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sabotage {
    /// The `n`th hook call (from 1) dies of a bad memory access.
    Crash(u32),
    /// The `n`th hook call never returns.
    Hang(u32),
    /// The child exits once it has answered its `n`th hook call, so it is gone before the next request.
    Exit(u32),
}

/// A C compiler that passed the conformance check, and where its binaries are cached.
#[derive(Debug)]
pub struct CEngine {
    command: Vec<String>,
    version: String,
    cache: PathBuf,
    /// `None` waits however long a call takes.
    timeout: Option<Duration>,
    sabotage: Option<Sabotage>,
    /// The waits for an answer of every child made from this engine.
    trips: Arc<AtomicU64>,
}

/// A built child for one Program.
pub(crate) struct Binary {
    pub exe: PathBuf,
    pub timeout: Option<Duration>,
    pub trips: Arc<AtomicU64>,
}

impl CEngine {
    /// The compiler `WB_CC` names (a command with any flags, split at spaces), or else the first of
    /// `cc`, `clang` and `gcc` that passes the check. The error says what was tried and how to get one.
    pub fn discover() -> Result<CEngine, String> {
        let named = std::env::var("WB_CC").ok().filter(|s| !s.trim().is_empty());
        let tried: Vec<String> = match &named {
            Some(c) => vec![c.clone()],
            None => CANDIDATES.iter().map(|c| c.to_string()).collect(),
        };
        let mut why = Vec::new();
        for command in &tried {
            match CEngine::checked(command) {
                Ok(e) => return Ok(e),
                Err(Fail::Setup(e)) => return Err(e),
                Err(Fail::Compiler(e)) => why.push(format!("`{command}`: {e}")),
            }
        }
        Err(format!(
            "no usable C compiler ({}). Install one: `xcode-select --install` on macOS, `apt install build-essential` on \
             Debian or Ubuntu; or set WB_CC to a compiler command.",
            why.join("; ")
        ))
    }

    /// `command` (split at spaces: `clang -arch x86_64`), if it passes the conformance check.
    pub fn with_compiler(command: &str) -> Result<CEngine, String> {
        CEngine::checked(command).map_err(Fail::why)
    }

    fn checked(command: &str) -> Result<CEngine, Fail> {
        let timeout = timeout_from_env().map_err(Fail::Setup)?;
        let command: Vec<String> = command.split_whitespace().map(String::from).collect();
        let Some(exe) = command.first() else {
            return Err(Fail::Compiler("an empty command".to_string()));
        };
        // the whole command: behind `xcrun` or `ccache` it is the compiler's version that is wanted
        let out = limited(
            Command::new(exe).args(&command[1..]).arg("--version"),
            Duration::from_secs(60),
        )
        .map_err(|e| Fail::Compiler(format!("not runnable: {e}")))?;
        if !out.status.success() {
            return Err(Fail::Compiler("`--version` fails".to_string()));
        }
        let version = String::from_utf8_lossy(&out.stdout).to_string();
        let engine = CEngine {
            command,
            version,
            cache: cache_dir()?,
            timeout,
            sabotage: None,
            trips: Arc::default(),
        };
        engine.conforms()?;
        Ok(engine)
    }

    /// Caches binaries under `dir`.
    pub fn cache_at(mut self, dir: PathBuf) -> CEngine {
        self.cache = dir;
        self
    }

    /// How long a call may go unanswered.
    pub fn timeout(mut self, after: Duration) -> CEngine {
        self.timeout = Some(after);
        self
    }

    /// Builds `fault` into every child made from now on (for tests).
    #[doc(hidden)]
    pub fn sabotage(mut self, fault: Sabotage) -> CEngine {
        self.sabotage = Some(fault);
        self
    }

    /// How many times the children made from this engine have been waited on: what a step costs in the pipe (for
    /// tests).
    #[doc(hidden)]
    pub fn round_trips(&self) -> u64 {
        self.trips.load(Ordering::Relaxed)
    }

    /// The command, as a message names it.
    pub fn compiler(&self) -> String {
        self.command.join(" ")
    }

    /// C11, `-ffp-contract=off` accepted, and a float and a 64-bit integer result that are known:
    /// with contraction the first sum is -2^-60, not 0.
    fn conforms(&self) -> Result<(), Fail> {
        const PROBE: &str = "#include <stdint.h>\n#include <stdio.h>\n\
             _Static_assert(sizeof(double) == 8, \"binary64\");\n\
             int main(void) {\n\
             \x20 volatile double a = 1.0 + 0x1p-30, b = 1.0 - 0x1p-30, c = -1.0;\n\
             \x20 volatile uint64_t m = UINT64_C(1234567890123), n = UINT64_C(98765432109);\n\
             \x20 double s = a * b + c;\n\
             \x20 printf(\"%d %llu\\n\", s == 0.0, (unsigned long long)(m * n));\n\
             \x20 return 0;\n}\n";
        const WANT: &str = "1 18099552748101529263\n";
        let answers = |exe: &Path| -> Result<(), String> {
            let out = limited(&mut Command::new(exe), Duration::from_secs(60))
                .map_err(|e| format!("what it built does not run: {e}"))?;
            let got = String::from_utf8_lossy(&out.stdout);
            if !out.status.success() || got != WANT {
                return Err(format!(
                    "it built a program that answers `{}`, not `{}`",
                    got.trim(),
                    WANT.trim()
                ));
            }
            Ok(())
        };
        let exe = self.binary(PROBE)?;
        if answers(&exe).is_ok() {
            return Ok(());
        }
        // a damaged cache entry is built again before the compiler is blamed
        let _ = std::fs::remove_file(&exe);
        answers(&self.binary(PROBE)?).map_err(Fail::Compiler)
    }

    /// The binary of `unit` (with bench-math's C when `unit` calls it), compiled unless cached.
    fn binary(&self, unit: &str) -> Result<PathBuf, Fail> {
        static N: AtomicU32 = AtomicU32::new(0);
        let math = unit.contains("double bm_");
        let mut key = wb_base::Sha256::new();
        for part in [&self.command.join("\0"), &self.version, &FLAGS.join(" "), unit] {
            key.update(&(part.len() as u64).to_le_bytes());
            key.update(part.as_bytes());
        }
        if math {
            key.update(bench_c::MATH_C.as_bytes());
            key.update(bench_c::MATH_H.as_bytes());
        }
        let key: String = key.finalize().iter().map(|b| format!("{b:02x}")).collect();
        let exe = self.cache.join(&key);
        if exe.is_file() {
            return Ok(exe);
        }
        let io = |what: &str, e: std::io::Error| {
            Fail::Setup(format!(
                "the C engine cannot {what} in its cache `{}`: {e}. Set WB_C_CACHE to a folder you can write.",
                self.cache.display()
            ))
        };
        let work = self.cache.join(format!(
            "build-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&work).map_err(|e| io("make a folder", e))?;
        let built = self.compile(&work, unit, math).map_err(Fail::Compiler);
        let done = built.and_then(|out| std::fs::rename(out, &exe).map_err(|e| io("move a binary", e)));
        let _ = std::fs::remove_dir_all(&work);
        done.map(|()| exe)
    }

    fn compile(&self, work: &Path, unit: &str, math: bool) -> Result<PathBuf, String> {
        let write = |name: &str, text: &str| -> Result<PathBuf, String> {
            let path = work.join(name);
            std::fs::File::create(&path)
                .and_then(|mut f| f.write_all(text.as_bytes()))
                .map_err(|e| format!("cannot write `{}`: {e}", path.display()))?;
            Ok(path)
        };
        let mut sources = vec![write("unit.c", unit)?];
        if math {
            write("bench_math.h", bench_c::MATH_H)?;
            sources.push(write("bench_math.c", bench_c::MATH_C)?);
        }
        let out = work.join("child");
        let (exe, rest) = self.command.split_first().ok_or("an empty command")?;
        let run = limited(
            Command::new(exe)
                .args(rest)
                .args(FLAGS)
                .arg("-o")
                .arg(&out)
                .args(&sources)
                .arg("-lm"),
            COMPILE_LIMIT,
        )
        .map_err(|e| format!("`{exe}` did not run: {e}"))?;
        if !run.status.success() {
            let said = String::from_utf8_lossy(&run.stderr);
            let first = said.lines().find(|l| l.contains("error")).unwrap_or("it said nothing");
            return Err(format!("`{}` cannot compile it: {first}", self.compiler()));
        }
        Ok(out)
    }

    /// A child running `lir`'s `hooks`, in that order the numbers a call names them by. A cached
    /// binary that does not start (a damaged file) is built again, once.
    pub(crate) fn start(&self, lir: &lir::Program, hooks: &[&str]) -> Result<ChildMem, String> {
        let em = bench_c::emit(lir, &Options::default()).map_err(|e| e.to_string())?;
        let unit = self.unit(lir, &em, hooks)?;
        let binary = || {
            self.binary(&unit).map_err(Fail::why).map(|exe| Binary {
                exe,
                timeout: self.timeout,
                trips: self.trips.clone(),
            })
        };
        let first = binary()?;
        ChildMem::spawn(&first).or_else(|_| {
            let _ = std::fs::remove_file(&first.exe);
            ChildMem::spawn(&binary()?)
        })
    }

    /// The emitted unit, the glue that names its entry wrappers and allocator, and the child's `main`.
    fn unit(&self, lir: &lir::Program, em: &Emitted, hooks: &[&str]) -> Result<String, String> {
        let symbol = |id: lir::FuncId| -> Result<&str, String> {
            em.functions
                .get(id.0 as usize)
                .map(|f| f.symbol.as_str())
                .ok_or_else(|| "a function the unit lacks".to_string())
        };
        let runtime = lir.runtime.as_ref().ok_or("no runtime")?;
        let (alloc, drop) = (symbol(runtime.alloc)?, symbol(runtime.drop)?);
        let alloc_status = lir.func(runtime.alloc).is_some_and(|f| f.status);
        let mut out = em.c.clone();
        out.push_str("\n/* ---- the child ---- */\n");
        out.push_str(&format!(
            "#define CH_LIMIT {}u\n#define CH_STACK ((size_t){STACK_BYTES}u)\n",
            bench_lir::region::DEFAULT_LIMIT
        ));
        out.push_str("static volatile int ch_leave;\n");
        out.push_str("static int ch_hook(Cx *x, u32 hook, u32 a, u32 r) {\n");
        match self.sabotage {
            Some(Sabotage::Crash(n)) => out.push_str(&format!(
                "  static u32 calls;\n  if (++calls == {n}u) {{ volatile int *bad = 0; *bad = 1; }}\n"
            )),
            Some(Sabotage::Hang(n)) => out.push_str(&format!(
                "  static u32 calls;\n  static volatile int spin = 1;\n  if (++calls == {n}u) while (spin) {{ }}\n"
            )),
            Some(Sabotage::Exit(n)) => {
                out.push_str(&format!("  static u32 calls;\n  if (++calls == {n}u) ch_leave = 1;\n"))
            }
            None => {}
        }
        out.push_str("  switch (hook) {\n");
        for (i, name) in hooks.iter().enumerate() {
            let wrapper = format!("entry${name}");
            let id = lir
                .find_func(&wrapper)
                .ok_or_else(|| format!("`{name}` has no entry wrapper"))?;
            out.push_str(&format!("  case {i}u: return (int){}(x, a, r).s;\n", symbol(id)?));
        }
        out.push_str("  default: return -1;\n  }\n}\n");
        let check = if alloc_status { "  if (v.s) return 1;\n" } else { "" };
        let rtype = em
            .functions
            .get(runtime.alloc.0 as usize)
            .and_then(|f| f.result.clone())
            .ok_or("an allocator with no result")?;
        out.push_str(&format!(
            "static int ch_alloc(Cx *x, u32 size, u32 *p) {{\n  {rtype} v = {alloc}(x, size);\n{check}  *p = v.r0;\n  return 0;\n}}\n"
        ));
        out.push_str(&format!(
            "static void ch_drop(Cx *x, u32 p, u32 heap) {{ (void){drop}(x, p, heap); }}\n"
        ));
        out.push_str(include_str!("../c/child.c"));
        Ok(out)
    }
}

/// `WB_C_TIMEOUT`: the seconds a call may go unanswered, 0 for no limit.
fn timeout_from_env() -> Result<Option<Duration>, String> {
    let Some(said) = std::env::var("WB_C_TIMEOUT").ok().filter(|s| !s.trim().is_empty()) else {
        return Ok(Some(DEFAULT_TIMEOUT));
    };
    match said.trim().parse::<u64>() {
        Ok(0) => Ok(None),
        Ok(n) => Ok(Some(Duration::from_secs(n))),
        Err(_) => Err(format!(
            "WB_C_TIMEOUT is `{said}`: it takes a number of seconds, 0 for no limit."
        )),
    }
}

/// What a command printed and how it ended.
struct Ran {
    status: ExitStatus,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

/// Runs `command` and kills it if it is not done within `limit`.
fn limited(command: &mut Command, limit: Duration) -> std::io::Result<Ran> {
    use std::io::Read;
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    // each pipe is drained as it fills, so a chatty compiler does not stall on a full one
    let drain = |pipe: Option<Box<dyn Read + Send>>| {
        std::thread::spawn(move || {
            let mut all = Vec::new();
            if let Some(mut p) = pipe {
                let _ = p.read_to_end(&mut all);
            }
            all
        })
    };
    let out = drain(child.stdout.take().map(|p| Box::new(p) as Box<dyn Read + Send>));
    let err = drain(child.stderr.take().map(|p| Box::new(p) as Box<dyn Read + Send>));
    let since = Instant::now();
    let mut wait = Duration::from_micros(100);
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if since.elapsed() >= limit {
            let _ = child.kill();
            let _ = child.wait();
            return Err(std::io::Error::other(format!("it was not done in {limit:?}")));
        }
        std::thread::sleep(wait);
        wait = (wait * 2).min(Duration::from_millis(5));
    };
    Ok(Ran {
        status,
        stdout: out.join().unwrap_or_default(),
        stderr: err.join().unwrap_or_default(),
    })
}

/// `WB_C_CACHE`, else `wb/c` under the user's cache folder, else under the temporary one. A folder that
/// cannot be written is dropped for the next candidate, and when the last one goes too the fallback is a
/// folder under the temporary directory, said in one line on stderr (the K2 finding: a sandboxed agent's
/// home is not writable, and the C engine must still run). `WB_C_CACHE`'s own folder is not probed here:
/// the user named it, so `binary`'s error names it when it cannot be written.
fn cache_dir() -> Result<PathBuf, Fail> {
    let var = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    if let Some(dir) = var("WB_C_CACHE") {
        return Ok(dir);
    }
    let mut why = Vec::new();
    for base in [
        var("XDG_CACHE_HOME").map(|d| d.join("wb/c")),
        var("HOME").map(|d| d.join(".cache/wb/c")),
    ]
    .into_iter()
    .flatten()
    {
        match writable(&base) {
            Ok(()) => return Ok(base),
            Err(e) => why.push(format!("{}: {e}", base.display())),
        }
    }
    let dir = std::env::temp_dir().join("wb-c");
    private(&dir)?;
    if !why.is_empty() {
        eprintln!(
            "note: the C engine's cache cannot be written ({}); built binaries go in `{}` instead. Set WB_C_CACHE to a folder you can write.",
            why.join("; "),
            dir.display()
        );
    }
    Ok(dir)
}

/// Whether `dir` exists (made if needed) and a file can be written in it.
fn writable(dir: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    // one name per call: threads of one process (the tests, a page's runs) reach this together, and a shared name has
    // one remove the file another is about to remove
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let probe = dir.join(format!(".wb-probe-{}-{n}", std::process::id()));
    std::fs::write(&probe, [])?;
    std::fs::remove_file(&probe)
}

/// This process's effective user id, read from the owner of a file made beside `dir` (std has no
/// `geteuid` and this crate has no `unsafe`).
#[cfg(unix)]
fn effective_uid(dir: &Path) -> std::io::Result<u32> {
    use std::os::unix::fs::MetadataExt;
    let beside = dir.parent().unwrap_or(Path::new("."));
    // one name per call: the tests (and a page's runs) call this from several threads of one process at once
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let probe = beside.join(format!(".wb-uid-{}-{n}", std::process::id()));
    let _ = std::fs::remove_file(&probe);
    std::fs::OpenOptions::new().write(true).create_new(true).open(&probe)?;
    let uid = std::fs::symlink_metadata(&probe).map(|m| m.uid());
    let _ = std::fs::remove_file(&probe);
    uid
}

/// The fallback cache folder under the temporary directory, which another user may share: made private
/// (mode 0700). One that exists is refused unless it is a real folder (no link) owned by this user and not
/// writable by others, so no planted file in it can run as this user's code.
fn private(dir: &Path) -> Result<(), Fail> {
    let why = |e: std::io::Error| {
        Fail::Setup(format!(
            "the C engine cannot use a cache folder `{}` under the temporary directory: {e}. Set WB_C_CACHE to a folder you can write.",
            dir.display()
        ))
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::{DirBuilderExt, MetadataExt};
        match std::fs::DirBuilder::new().mode(0o700).create(dir) {
            Ok(()) => return writable(dir).map_err(why),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(why(e)),
        }
        // not `metadata`: a link planted here would name a folder of the planter's choosing
        let meta = std::fs::symlink_metadata(dir).map_err(why)?;
        if !meta.is_dir() {
            return Err(Fail::Setup(format!(
                "`{}` is no folder, so the C engine cannot cache binaries in it. Set WB_C_CACHE to a folder you can write.",
                dir.display()
            )));
        }
        if meta.uid() != effective_uid(dir).map_err(why)? {
            return Err(Fail::Setup(format!(
                "`{}` is a cache folder not owned by you, so another user may have planted programs in it (a mode of 0700 does not stop an ACL granting them access). Remove it, or set WB_C_CACHE to a folder you own.",
                dir.display()
            )));
        }
        if meta.mode() & 0o022 != 0 {
            return Err(Fail::Setup(format!(
                "`{}` is a cache folder writable by others, so the programs it holds cannot be trusted. Remove it, or set WB_C_CACHE to a folder you own.",
                dir.display()
            )));
        }
    }
    #[cfg(not(unix))]
    {
        std::fs::create_dir_all(dir).map_err(why)?;
    }
    writable(dir).map_err(why)
}
