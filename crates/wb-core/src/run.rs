//! Checks and runs a function of the open document by calling the `wb` verbs, so the page and
//! the command line cannot disagree.

use crate::result::Outcome;
use bench_check::{FileId, MemorySources, SourceProvider, check};
use bench_wasm::engine::Compiler;
use std::cell::RefCell;
use wb_abi::schema::severity;
use wb_abi::{RunDiag, RunJob, RunOutcome, RunReport};
use wb_base::{Severity, Value, canonical, parse};
use wb_commands::{Exit, Host, run_cli};

/// The one document the page has open, as a `wb` host: no other file exists, and the packages are the job's.
pub(crate) struct OpenDoc<'a> {
    pub(crate) name: &'a str,
    pub(crate) text: &'a str,
    pub(crate) sources: &'a MemorySources,
    /// The page's compiled-code engine, when the thin layer provides one.
    pub(crate) compiler: Option<&'a RefCell<Compiler>>,
}

impl SourceProvider for OpenDoc<'_> {
    fn file(&self, _path: &str) -> Option<String> {
        None
    }
    fn package(&self, _name: &str) -> Option<String> {
        None
    }
    fn package_paths(&self, name: &str) -> Option<Vec<String>> {
        self.sources.package_paths(name)
    }
    fn package_file(&self, name: &str, path: &str) -> Option<String> {
        self.sources.package_file(name, path)
    }
    fn data_file(&self, package: Option<&str>, path: &str) -> Option<&[u8]> {
        self.sources.data_file(package, path)
    }
    fn data_glob(&self, package: Option<&str>, pattern: &str) -> Option<Vec<String>> {
        self.sources.data_glob(package, pattern)
    }
}

impl Host for OpenDoc<'_> {
    fn read_entry(&self, path: &str) -> Result<String, String> {
        if path == self.name {
            Ok(self.text.to_string())
        } else {
            Err("no such document".into())
        }
    }
    fn read_bytes(&self, _path: &str) -> Result<Vec<u8>, String> {
        Err("the page reads no files".into())
    }
    fn write_file(&self, _path: &str, _bytes: &[u8]) -> Result<(), String> {
        Err("the page writes no files".into())
    }
    fn compiler(&self) -> Option<&RefCell<Compiler>> {
        self.compiler
    }
}

/// `wb bench run <name> <function>` on `text`, as an outcome: with `--engine wasm` when the page
/// hosts a compiler (a program it cannot run falls back to the IR interpreter, which the answer's
/// stderr names and this does not show), on the tree walker otherwise.
pub fn run_function(name: &str, text: &str, function: &str, compiler: Option<&RefCell<Compiler>>) -> Outcome {
    run_function_in(name, text, function, &MemorySources::default(), compiler)
}

/// [`run_function`] with the packages `sources` holds.
pub fn run_function_in(
    name: &str,
    text: &str,
    function: &str,
    sources: &MemorySources,
    compiler: Option<&RefCell<Compiler>>,
) -> Outcome {
    let mut args = vec![
        "bench".to_string(),
        "run".into(),
        name.to_string(),
        function.to_string(),
    ];
    if compiler.is_some() {
        args.extend(["--engine".to_string(), "wasm".into()]);
    }
    let out = run_cli(
        &args,
        &OpenDoc {
            name,
            text,
            sources,
            compiler,
        },
    );
    interpret(out.exit, &out.stdout, &out.stderr)
}

/// A settle's work, as the run worker does it: checks the job's text and, when it is clean, runs
/// the chosen function. The editor core never calls this; it applies the report.
pub fn run_job(job: &RunJob, compiler: Option<&RefCell<Compiler>>) -> RunReport {
    let sources = crate::sources::sources_of(&job.files);
    let c = check(&job.name, &job.text, &sources);
    let diags = c
        .diagnostics
        .iter()
        .filter(|d| d.file == FileId(0))
        .map(|d| RunDiag {
            start: d.diagnostic.range.start as u32,
            end: d.diagnostic.range.end as u32,
            severity: match d.diagnostic.severity {
                Severity::Error => severity::ERROR,
                Severity::Warning => severity::WARNING,
            },
            code: d.diagnostic.code.clone(),
            message: d.diagnostic.message.clone(),
            tip: d.diagnostic.tip.clone(),
        })
        .collect();
    let outcome = match (&job.function, c.ok()) {
        (_, false) => Outcome::Idle("Fix the findings to run a function.".into()),
        (None, true) => Outcome::Idle("This file has no function without parameters to run.".into()),
        (Some(f), true) => run_function_in(&job.name, &job.text, f, &sources, compiler),
    };
    RunReport {
        job: job.job,
        diags,
        outcome: to_wire(&outcome),
        ..RunReport::default()
    }
}

/// An outcome as a report carries it: values as canonical JSON text.
fn to_wire(o: &Outcome) -> RunOutcome {
    match o {
        Outcome::Idle(s) => RunOutcome::Idle(s.clone()),
        Outcome::Value(v) => RunOutcome::Value(canonical(v)),
        Outcome::Failed(v) => RunOutcome::Failed(canonical(v)),
        Outcome::Stopped(s) => RunOutcome::Stopped(s.clone()),
    }
}

/// The outcome a report carries; JSON that does not parse is a stop that says so.
pub fn from_wire(o: &RunOutcome) -> Outcome {
    let value = |s: &str| parse(s).map_err(|_| Outcome::Stopped(format!("the result is not JSON: {s}")));
    match o {
        RunOutcome::Idle(s) => Outcome::Idle(s.clone()),
        RunOutcome::Value(s) => value(s).map_or_else(|e| e, Outcome::Value),
        RunOutcome::Failed(s) => value(s).map_or_else(|e| e, Outcome::Failed),
        RunOutcome::Stopped(s) => Outcome::Stopped(s.clone()),
    }
}

/// What a `wb bench run` answer means.
pub fn interpret(exit: Exit, stdout: &str, stderr: &str) -> Outcome {
    match exit {
        Exit::Ok => match parse(stdout.trim()) {
            Ok(v) => Outcome::Value(v),
            Err(_) => Outcome::Stopped(format!("the result is not JSON: {}", stdout.trim())),
        },
        Exit::No => match parse(stdout.trim()) {
            Ok(Value::Object(o)) if o.len() == 1 && o.contains_key("failed") => {
                Outcome::Failed(o.get("failed").cloned().unwrap_or(Value::Null))
            }
            _ => Outcome::Stopped(stderr.trim().to_string()),
        },
        _ => Outcome::Stopped(stderr.trim().to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bench_wasm::engine::Backend;
    use std::cell::Cell;
    use std::rc::Rc;

    const SRC: &str = "bench 1\n\
fn n() -> int { return 42 }\n\
fn pts() -> [vec2] { return [vec2(0.0, 1.0), vec2(2.0, 3.0)] }\n\
fn bad() -> int fails { fail(\"nope\") }\n\
fn loops() -> int { var i = 0\n while true { i += 1 }\n return i }\n\
fn idx() -> int { let xs: [int] = []\n return xs[3] }\n";

    #[test]
    fn a_value_function_gives_its_json() {
        assert_eq!(
            run_function("a.bench", SRC, "n", None),
            Outcome::Value(Value::Number(42.0))
        );
        let Outcome::Value(v) = run_function("a.bench", SRC, "pts", None) else {
            panic!("not a value")
        };
        assert_eq!(wb_base::canonical(&v), "[[0,1],[2,3]]");
    }

    #[test]
    fn a_failure_a_budget_and_a_trap_are_stops_with_their_words() {
        assert_eq!(
            run_function("a.bench", SRC, "bad", None),
            Outcome::Failed(Value::string("nope"))
        );
        let Outcome::Stopped(s) = run_function("a.bench", SRC, "loops", None) else {
            panic!("a loop must stop")
        };
        assert!(s.starts_with("trap "), "{s}");
        let Outcome::Stopped(t) = run_function("a.bench", SRC, "idx", None) else {
            panic!("an index trap must stop")
        };
        assert!(t.contains("trap"), "{t}");
    }

    /// A backend whose instantiator refuses, counting how often the engine asked: enough to show
    /// the page's run reached the compiled engine, which then fell back to the interpreter.
    struct Refusing(Rc<Cell<u32>>);

    impl Backend for Refusing {
        fn instantiate(&mut self, _bytes: &[u8], _block: u32) -> Result<u32, i32> {
            self.0.set(self.0.get() + 1);
            // -2: the core lacks an import the module needs, a fact about the module that is
            // remembered. (-1 can be a full table, which is asked again: bench-wasm's engine tests.)
            Err(-2)
        }
        fn release(&mut self, _first: u32, _n: u32) {}
        fn state_alloc(&mut self, _bytes: u32) -> Option<u32> {
            Some(16)
        }
        fn state_free(&mut self, _addr: u32) {}
        fn run_free(&mut self) {}
        fn run_chunk(&mut self, _min: u32) -> Option<u32> {
            None
        }
        fn call_entry(&mut self, _slot: u32, _args: u32, _result: u32) -> Option<i32> {
            None
        }
        fn call_alloc(&mut self, _slot: u32, _size: u32) -> u32 {
            0
        }
        fn call_drop(&mut self, _slot: u32, _address: u32, _heap: u32) {}
        fn load(&self, _mem: bench_lir::Mem, _addr: u32) -> Option<u64> {
            None
        }
        fn store(&mut self, _mem: bench_lir::Mem, _addr: u32, _bits: u64) -> Option<()> {
            Some(())
        }
        fn read_bytes(&self, _addr: u32, _len: u32) -> Option<Vec<u8>> {
            None
        }
        fn write_bytes(&mut self, _addr: u32, _bytes: &[u8]) -> Option<()> {
            Some(())
        }
    }

    #[test]
    fn a_hosted_compiler_is_asked_to_run_and_the_answer_is_the_same() {
        let asked = Rc::new(Cell::new(0));
        let compiler = RefCell::new(Compiler::new(Box::new(Refusing(asked.clone()))));
        assert_eq!(
            run_function("a.bench", SRC, "n", Some(&compiler)),
            Outcome::Value(Value::Number(42.0))
        );
        assert_eq!(asked.get(), 1, "the run went to the compiler's instantiator");
        assert_eq!(
            run_function("a.bench", SRC, "bad", Some(&compiler)),
            Outcome::Failed(Value::string("nope"))
        );
        assert_eq!(asked.get(), 2);
        // A program the instantiator refused is not lowered and encoded again on the next run.
        assert_eq!(
            run_function("a.bench", SRC, "n", Some(&compiler)),
            Outcome::Value(Value::Number(42.0))
        );
        assert_eq!(asked.get(), 2, "the refusal was remembered");
    }

    #[test]
    fn without_a_compiler_the_run_never_asks_one() {
        let asked = Rc::new(Cell::new(0));
        let _compiler = RefCell::new(Compiler::new(Box::new(Refusing(asked.clone()))));
        assert_eq!(
            run_function("a.bench", SRC, "n", None),
            Outcome::Value(Value::Number(42.0))
        );
        assert_eq!(asked.get(), 0);
    }

    #[test]
    fn an_unknown_function_is_a_stop_that_names_the_choices() {
        let Outcome::Stopped(s) = run_function("a.bench", SRC, "nothing", None) else {
            panic!("must stop")
        };
        assert!(s.contains("no function `nothing`"), "{s}");
    }
}
