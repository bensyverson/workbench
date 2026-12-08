//! The tool's input: a Bench snippet calling the `wb` verbs as functions. It is the body of `fn main() -> String`, checked
//! by bench-check with the verbs as core signatures and run by bench-eval, which answers a call of one by asking the
//! [`World`]; nothing else is in scope, so the code has no page privileges. A bare command line is shorthand.

use crate::file_kind::{Document, FileKind};
use crate::shorthand::command_to_snippet;
use bench_check::{FixOptions, MemorySources, check_with_core};
use bench_eval::{Budget, HostCalls, Outcome, Program, RunError, Val};
use std::cell::RefCell;
use std::rc::Rc;
use wb_base::OffsetMap;

/// The most Programs or functions one `play()` runs.
const MAX_PLAYED: usize = 4;

/// The verbs: name and Bench parameter list. Every one answers a `String`.
pub const VERBS: &[(&str, &str)] = &[
    ("source", ""),
    ("report", ""),
    ("check", ""),
    ("show", ""),
    ("build", ""),
    ("at", "place: String"),
    ("play", "until: String = \"\", inputs: [String] = []"),
    ("apply", "text: String"),
    ("edit", "find: String, replace: String"),
    ("editAll", "pairs: [[String]]"),
    ("fix", ""),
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
    /// The kind of file in force; a workbench file unless it builds and holds none.
    fn kind(&mut self) -> FileKind {
        FileKind::Workbench
    }
    /// The file in force as a snippet sees it, when it builds: its records and functions are then in the snippet's scope.
    fn document(&mut self) -> Option<Document> {
        None
    }
    /// Whether the text moved since the agent last read it (`source()`, or the prompt): a whole-text `apply` is then refused.
    fn moved(&mut self) -> bool {
        false
    }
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

    fn kind(&self) -> FileKind {
        self.world.borrow_mut().kind()
    }

    fn name(&self) -> String {
        self.world
            .borrow_mut()
            .document()
            .map_or_else(|| "this file".to_owned(), |d| d.name)
    }

    /// `check()`: a workbench file's composition; any other file's findings, and whether it builds.
    fn check(&self) -> String {
        if self.kind() == FileKind::Workbench {
            return self.cli(&["check"], &[]);
        }
        let a = self.world.borrow_mut().cli(&["bench", "check"], &[]);
        if a.exit != 0 {
            return format!("{}\n(exit {})", a.text.trim_end(), a.exit);
        }
        format!("{}{}", a.text, self.cli(&["bench", "build"], &[]))
    }

    fn show(&self) -> String {
        let kind = self.kind();
        if kind == FileKind::Workbench {
            return self.cli(&["show"], &[]);
        }
        let head = kind.show_head(&self.name());
        format!("{head}{}", self.world.borrow_mut().report())
    }

    fn play(&self, until: &str, inputs: &[String]) -> String {
        let mut time: Vec<String> = Vec::new();
        if !until.is_empty() {
            time.push("--until".into());
            time.push(until.to_owned());
        }
        // each row is a log input, as the command line takes it
        for row in inputs {
            time.push("--input".into());
            time.push(row.clone());
        }
        // the last instant only: a run prints a block per step
        time.push("--last".into());
        match self.kind() {
            FileKind::Workbench => self.cli(&["play"], &time),
            FileKind::Programs(ps) => {
                let many = ps.len() > 1;
                let mut out = String::new();
                for p in ps.iter().take(MAX_PLAYED) {
                    let mut rest = vec!["--program".to_owned(), p.name.clone()];
                    rest.extend(time.iter().cloned());
                    if many {
                        out.push_str(&format!("== {}\n", p.name));
                    }
                    out.push_str(&self.cli(&["bench", "play"], &rest));
                }
                out
            }
            FileKind::Library(_) if !inputs.is_empty() => {
                "this file has no Program to play, so there is nothing to send an input row to. Call its functions in your code, with their own values.".into()
            }
            FileKind::Library(fns) if fns.is_empty() => {
                "this file has no Program to play and no function without parameters. Call its functions in your code, with their own values.".into()
            }
            FileKind::Library(fns) => {
                let mut out = String::new();
                for f in fns.iter().take(MAX_PLAYED) {
                    out.push_str(&format!("== {f}()\n"));
                    out.push_str(&self.cli(&["bench", "run"], std::slice::from_ref(f)));
                }
                out
            }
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

    /// `fix()`: the checker's safe fixes to the file in force, by `bench_check::fix` (the engine `wb bench fix` runs),
    /// written as one text through the same build-first path as `edit`. Only the open file is written.
    fn fix(&self) -> String {
        let doc = self.world.borrow_mut().document();
        let Some(doc) = doc else {
            return "changed nothing: no file is open to fix.".to_owned();
        };
        let fixed = bench_check::fix(&doc.name, &doc.text, &doc.sources, &FixOptions::default());
        let mine: Vec<String> = fixed
            .applied
            .iter()
            .filter(|a| a.file == doc.name)
            .map(|a| format!("{} line {}", a.code, a.line))
            .collect();
        let elsewhere = fixed.applied.len() - mine.len();
        let mut notes = String::new();
        if elsewhere > 0 {
            notes.push_str(&format!(
                "\n{elsewhere} fix{} in other files {} left: you can change only this file.",
                if elsewhere == 1 { "" } else { "es" },
                if elsewhere == 1 { "is" } else { "are" }
            ));
        }
        if fixed.skipped_suggested > 0 {
            let n = fixed.skipped_suggested;
            notes.push_str(&format!(
                "\n{n} suggested fix{} left: {} may change what the program means, so judge {} yourself (`check()` lists {}).",
                if n == 1 { " is" } else { "es are" },
                if n == 1 { "it" } else { "they" },
                if n == 1 { "it" } else { "them" },
                if n == 1 { "it" } else { "them" },
            ));
        }
        let after = fixed.files.iter().find(|f| f.path == doc.name).map(|f| f.after.clone());
        match after {
            Some(text) if !mine.is_empty() => {
                let wrote = self.put(&text);
                if wrote.starts_with("changed nothing") {
                    return format!("{wrote}{notes}");
                }
                format!(
                    "fixed {} in {}: {}\n{wrote}{notes}",
                    mine.len(),
                    doc.name,
                    mine.join(", ")
                )
            }
            _ => format!("nothing to fix: the checker has no safe fix for {}.{notes}", doc.name),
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

fn strings(args: &[Val], i: usize) -> Vec<String> {
    match args.get(i) {
        Some(Val::List(items)) => items
            .iter()
            .filter_map(|v| match v {
                Val::Str(s) => Some((**s).clone()),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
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
            "check" => self.check(),
            "show" => self.show(),
            "build" => self.cli(&["bench", "build"], &[]),
            "at" => self.cli(&["bench", "at"], &[string(args, 0)]),
            "fix" => self.fix(),
            "play" => self.play(&string(args, 0), &strings(args, 1)),
            "apply" => {
                if self.world.borrow_mut().moved() {
                    "changed nothing: the text has changed since you read it (the person may have typed). Call `source()` again and apply on that, or use `edit` or `editAll`, which read the text again themselves.".to_owned()
                } else {
                    self.put(&string(args, 0))
                }
            }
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

/// The name the snippet's function has in the file it is checked in.
const SNIPPET_FN: &str = "wb_agent_snippet";

/// The snippet made into a file, and how to read a finding or a trap in it back as a line of the snippet.
struct Wrapped {
    file: String,
    /// The lines before the snippet's first.
    head_lines: u32,
    /// Bytes of the file before the snippet's function: a finding before it is the document's.
    code_at: usize,
}

impl Wrapped {
    /// The snippet alone: the body of a function in an empty file.
    fn alone(code: &str) -> Wrapped {
        let head = "bench 1\n";
        Wrapped::around(head, code)
    }

    /// The snippet after the open document, so the document's records, constants and functions are in its scope.
    fn after(doc: &str, code: &str) -> Wrapped {
        let mut head = doc.to_owned();
        if !head.ends_with('\n') {
            head.push('\n');
        }
        head.push_str("\n// the code the agent ran\n");
        Wrapped::around(&head, code)
    }

    fn around(head: &str, code: &str) -> Wrapped {
        let head = format!("{head}pub fn {SNIPPET_FN}() -> String {{\n");
        Wrapped {
            head_lines: head.matches('\n').count() as u32,
            code_at: head.len(),
            file: format!("{head}{code}\n}}\n"),
        }
    }

    fn line(&self, offset: usize) -> u32 {
        let map = OffsetMap::new(&self.file);
        map.position(offset)
            .map_or(1, |p| p.line.saturating_sub(self.head_lines).max(1))
    }
}

fn refused(rows: String) -> Call {
    Call {
        result: rows,
        error: true,
    }
}

fn finding_rows(w: &Wrapped, ck: &bench_check::Checked, only_snippet: bool) -> Vec<String> {
    let mut rows = Vec::new();
    for d in ck.diagnostics.iter().filter(|d| d.file.0 == 0) {
        let g = &d.diagnostic;
        if only_snippet && g.range.start < w.code_at {
            continue;
        }
        rows.push(format!(
            "line {} of your code, column {}: {} {}",
            w.line(g.range.start),
            OffsetMap::new(&w.file)
                .position(g.range.start)
                .map_or(1, |p| p.column + 1),
            g.code,
            g.message
        ));
        if !g.tip.is_empty() {
            rows.push(format!("  tip: {}", g.tip));
        }
    }
    rows
}

/// The input of one tool call: a snippet, or a bare command line, run against `world`.
///
/// The snippet sees the open document's top-level records, constants and functions when the document builds, so it calls
/// them with Bench values directly. It still cannot change the document: only `apply`, `edit` and `editAll` write.
pub fn run_input(input: &str, world: &mut dyn World) -> Call {
    let snippet = command_to_snippet(input);
    let code = snippet.as_deref().unwrap_or(input);
    let doc = world.document();
    let mut broken = false;
    let mut chosen: Option<(Wrapped, bench_check::Checked)> = None;
    if let Some(d) = &doc {
        let w = Wrapped::after(&d.text, code);
        let ck = check_with_core(&d.name, &w.file, &d.sources, &host_decls());
        let own = ck.diagnostics.iter().any(|x| {
            x.file.0 == 0 && x.diagnostic.severity == wb_base::Severity::Error && x.diagnostic.range.start < w.code_at
        });
        if own {
            broken = true;
        } else {
            chosen = Some((w, ck));
        }
    }
    let (w, ck) = chosen.unwrap_or_else(|| {
        let w = Wrapped::alone(code);
        let ck = check_with_core("snippet.bench", &w.file, &MemorySources::new(), &host_decls());
        (w, ck)
    });
    if !ck.ok() {
        let mut rows = finding_rows(&w, &ck, true);
        rows.push("the code did not run".to_string());
        rows.push("The code is the body of a function that must `return` a String.".to_string());
        if broken {
            rows.push(
                "The open file does not build, so its records and functions are not in scope here; `check()` lists why."
                    .to_string(),
            );
        }
        return refused(rows.join("\n"));
    }
    let mut program = match Program::new(&ck, Budget::default()) {
        Ok(p) => p,
        Err(e) => return refused(format!("the code did not run: {e:?}")),
    };
    program.set_host(Rc::new(Verbs {
        world: RefCell::new(world),
    }));
    match program.call(SNIPPET_FN, Vec::new()) {
        Ok(Outcome::Value(Val::Str(ref s))) => Call {
            result: crate::tool::cut(s),
            error: false,
        },
        Ok(other) => refused(format!("the code returned {other:?}, not a String")),
        Err(RunError::Trap(t)) => {
            let at = if t.span.start >= w.code_at {
                format!(" at line {} of your code", w.line(t.span.start))
            } else {
                " in the open file's own code".to_owned()
            };
            refused(format!(
                "the code was stopped by a `{}` trap{at}. A call is cut off at a budget of steps, depth and cells.",
                t.kind.code()
            ))
        }
        Err(e) => refused(format!("the code could not run: {e:?}")),
    }
}
