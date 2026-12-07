//! The tool's input: a Bench snippet calling the `wb` verbs as functions. It is the body of `fn main() -> String`, checked
//! by bench-check with the verbs as core signatures and run by bench-eval, which answers a call of one by asking the
//! [`World`]; nothing else is in scope, so the code has no page privileges. A bare command line is shorthand.

use crate::shorthand::command_to_snippet;
use bench_check::{MemorySources, check_with_core};
use bench_eval::{Budget, HostCalls, Outcome, Program, RunError, Val};
use std::cell::RefCell;
use std::rc::Rc;
use wb_base::OffsetMap;

/// The verbs: name and Bench parameter list. Every one answers a `String`.
pub const VERBS: &[(&str, &str)] = &[
    ("source", ""),
    ("report", ""),
    ("check", ""),
    ("show", ""),
    ("build", ""),
    ("play", "until: String = \"\""),
    ("run", "function: String, args: String = \"[]\""),
    ("apply", "text: String"),
    ("edit", "find: String, replace: String"),
    ("editAll", "pairs: [[String]]"),
];

/// The verbs' signatures as the core file's own are written, for [`bench_check::check_with_core`].
pub fn host_decls() -> String {
    VERBS
        .iter()
        .map(|(name, params)| format!("fn {name}({params}) -> String {{}}\n"))
        .collect()
}

/// What a `wb` command answered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CliAnswer {
    pub text: String,
    pub exit: u32,
}

/// The workbench the verbs act on. The page's implementation answers from the session; a test's from a stand-in.
pub trait World {
    /// The text in force.
    fn source(&mut self) -> String;
    /// What the person's page lists now: the file, its status, its diagnostics.
    fn report(&mut self) -> String;
    /// The `wb` command `verb` (`["play"]`, `["bench", "run"]`) on the file in force, then `rest`.
    fn cli(&mut self, verb: &[&str], rest: &[String]) -> CliAnswer;
    /// Whether `text` would be taken: `Err` is the findings that refuse it. Changes nothing.
    fn try_text(&mut self, text: &str) -> Result<String, String>;
    /// Puts `text` in force. `Err` says why not (the text moved, the request is over); nothing then changed.
    fn write(&mut self, text: &str) -> Result<String, String>;
}

struct Verbs<'w> {
    world: RefCell<&'w mut dyn World>,
}

impl Verbs<'_> {
    fn cli(&self, verb: &[&str], rest: &[String]) -> String {
        let a = self.world.borrow_mut().cli(verb, rest);
        if a.exit == 0 {
            a.text
        } else {
            format!("{}\n(exit {})", a.text.trim_end(), a.exit)
        }
    }

    fn put(&self, text: &str) -> String {
        let tried = self.world.borrow_mut().try_text(text);
        match tried {
            Err(rows) => format!("changed nothing: the text does not build.\n{rows}"),
            Ok(_) => match self.world.borrow_mut().write(text) {
                Ok(done) => done,
                Err(why) => format!("changed nothing: {why}"),
            },
        }
    }

    /// The pairs in order, each `find` occurring exactly once in the text the pairs before it left; all or none.
    fn edits(&self, pairs: &[(String, String)]) -> String {
        let mut text = self.world.borrow_mut().source();
        for (i, (find, replace)) in pairs.iter().enumerate() {
            let at = if pairs.len() > 1 {
                format!("pair {}: ", i + 1)
            } else {
                String::new()
            };
            if find.is_empty() {
                return format!("changed nothing: {at}`find` is empty.");
            }
            match text.matches(find.as_str()).count() {
                1 => text = text.replacen(find.as_str(), replace, 1),
                0 => {
                    return format!(
                        "changed nothing: {at}`find` was not found in the text. Read `source()` again and copy it exactly, spaces and line breaks included."
                    );
                }
                n => {
                    return format!(
                        "changed nothing: {at}`find` occurs {n} times; it must occur exactly once. Include more of the text around it."
                    );
                }
            }
        }
        self.put(&text)
    }
}

fn string(args: &[Val], i: usize) -> String {
    match args.get(i) {
        Some(Val::Str(s)) => (**s).clone(),
        _ => String::new(),
    }
}

impl HostCalls for Verbs<'_> {
    fn handles(&self, name: &str) -> bool {
        VERBS.iter().any(|(n, _)| *n == name)
    }

    fn call(&self, name: &str, args: &[Val]) -> Val {
        let out = match name {
            "source" => self.world.borrow_mut().source(),
            "report" => self.world.borrow_mut().report(),
            "check" => self.cli(&["check"], &[]),
            "show" => self.cli(&["show"], &[]),
            "build" => self.cli(&["bench", "build"], &[]),
            "play" => {
                let until = string(args, 0);
                // the last instant only: a run prints a block per step
                let rest: Vec<String> = if until.is_empty() {
                    vec!["--last".into()]
                } else {
                    vec!["--until".into(), until, "--last".into()]
                };
                self.cli(&["play"], &rest)
            }
            "run" => {
                let given = string(args, 1);
                let json = if given.is_empty() { "[]".to_string() } else { given };
                self.cli(&["bench", "run"], &[string(args, 0), json])
            }
            "apply" => self.put(&string(args, 0)),
            "edit" => self.edits(&[(string(args, 0), string(args, 1))]),
            "editAll" => {
                let mut pairs = Vec::new();
                if let Some(Val::List(items)) = args.first() {
                    for item in items.iter() {
                        match item {
                            Val::List(p) if p.len() == 2 => pairs.push((string(p, 0), string(p, 1))),
                            _ => {
                                return Val::Str(Rc::new("changed nothing: each pair is [find, replace].".to_string()));
                            }
                        }
                    }
                }
                self.edits(&pairs)
            }
            _ => String::new(),
        };
        Val::Str(Rc::new(out))
    }
}

/// What one tool call answered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Call {
    pub result: String,
    /// The code did not run to a value: a finding, a trap, a wrong return.
    pub error: bool,
}

/// The lines the file has before the snippet's first.
const HEADER_LINES: u32 = 2;
const WRAP_HEAD: &str = "bench 1\npub fn main() -> String {\n";

fn refused(rows: String) -> Call {
    Call {
        result: rows,
        error: true,
    }
}

/// The input of one tool call: a snippet, or a bare command line, run against `world`.
pub fn run_input(input: &str, world: &mut dyn World) -> Call {
    let snippet = command_to_snippet(input);
    let code = snippet.as_deref().unwrap_or(input);
    let file = format!("{WRAP_HEAD}{code}\n}}\n");
    let ck = check_with_core("snippet.bench", &file, &MemorySources::new(), &host_decls());
    if !ck.ok() {
        let map = OffsetMap::new(&file);
        let mut rows = Vec::new();
        for d in ck.diagnostics.iter().filter(|d| d.file.0 == 0) {
            let g = &d.diagnostic;
            let at = map.position(g.range.start).map_or(String::new(), |p| {
                format!(
                    "line {} of your code, column {}: ",
                    p.line.saturating_sub(HEADER_LINES).max(1),
                    p.column + 1
                )
            });
            rows.push(format!("{at}{} {}", g.code, g.message));
            if !g.tip.is_empty() {
                rows.push(format!("  tip: {}", g.tip));
            }
        }
        rows.push("the code did not run".to_string());
        rows.push("The code is the body of a function that must `return` a String.".to_string());
        return refused(rows.join("\n"));
    }
    let mut program = match Program::new(&ck, Budget::default()) {
        Ok(p) => p,
        Err(e) => return refused(format!("the code did not run: {e:?}")),
    };
    program.set_host(Rc::new(Verbs {
        world: RefCell::new(world),
    }));
    match program.call("main", Vec::new()) {
        Ok(Outcome::Value(Val::Str(ref s))) => Call {
            result: crate::tool::cut(s),
            error: false,
        },
        Ok(other) => refused(format!("the code returned {other:?}, not a String")),
        Err(RunError::Trap(t)) => {
            let map = OffsetMap::new(&file);
            let at = map.position(t.span.start).map_or(String::new(), |p| {
                format!(" at line {} of your code", p.line.saturating_sub(HEADER_LINES).max(1))
            });
            refused(format!(
                "the code was stopped by a `{}` trap{at}. A call is cut off at a budget of steps, depth and cells.",
                t.kind.code()
            ))
        }
        Err(e) => refused(format!("the code could not run: {e:?}")),
    }
}
