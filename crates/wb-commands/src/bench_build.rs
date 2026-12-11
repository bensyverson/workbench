//! `wb bench build`: build time (every top-level `let` once, then each Program's `check` and
//! `describe`) over bench-eval's `Program::build`.

use crate::bench::{findings_text, internal_output, parse_args, place, plural, text_of, trap_output, unreadable};
use crate::help;
use crate::{Exit, Host, Output};
use bench_check::{Checked, FileId};
use bench_eval::{Budget, BuildError, Level, Problem, Program, RunError, Trap};
use wb_base::{OffsetMap, Span, Value, canonical};

fn level_name(l: Level) -> &'static str {
    match l {
        Level::Error => "error",
        Level::Warning => "warning",
    }
}

/// Line and column, both from 1 (the column in UTF-16 units), as `check` reports them.
fn line_col(c: &Checked, host: &dyn Host, entry: &str, file: FileId, span: Span) -> Option<(u32, u32)> {
    let text = text_of(c, host, entry, file)?;
    OffsetMap::new(&text)
        .position(span.start)
        .map(|p| (p.line, p.column + 1))
}

pub(crate) fn problem_rows(c: &Checked, host: &dyn Host, entry: &str, problems: &[Problem]) -> String {
    let mut s = String::new();
    for p in problems {
        let at = place(c, host, entry, p.file, p.span);
        s.push_str(&format!("{at} {} {} {}\n", level_name(p.level), p.code, p.message));
        if let Some(t) = p.tip.as_deref().filter(|t| !t.is_empty()) {
            s.push_str(&format!("  tip: {t}\n"));
        }
    }
    s
}

pub(crate) fn problem_json(c: &Checked, host: &dyn Host, entry: &str, p: &Problem) -> Value {
    let pos = line_col(c, host, entry, p.file, p.span);
    Value::object([
        ("program", Value::string(p.program.clone())),
        ("code", Value::string(p.code.clone())),
        ("level", Value::string(level_name(p.level))),
        ("message", Value::string(p.message.clone())),
        ("tip", p.tip.clone().map_or(Value::Null, Value::string)),
        ("file", Value::string(crate::bench::shown_path(c, host, p.file))),
        ("line", pos.map_or(Value::Null, |(l, _)| Value::Number(f64::from(l)))),
        ("column", pos.map_or(Value::Null, |(_, k)| Value::Number(f64::from(k)))),
    ])
}

fn json_doc(ok: bool, programs: &[String], problems: Vec<Value>, extra: Option<(&str, Value)>) -> String {
    let mut fields = vec![
        ("ok", Value::Bool(ok)),
        (
            "programs",
            Value::Array(programs.iter().cloned().map(Value::string).collect()),
        ),
        ("problems", Value::Array(problems)),
    ];
    fields.extend(extra);
    canonical(&Value::object(fields)) + "\n"
}

fn trap_json(c: &Checked, host: &dyn Host, entry: &str, t: &Trap) -> Value {
    let pos = line_col(c, host, entry, t.file, t.span);
    Value::object([
        ("kind", Value::string(t.kind.code())),
        ("message", Value::string(t.kind.message())),
        ("file", Value::string(crate::bench::shown_path(c, host, t.file))),
        ("line", pos.map_or(Value::Null, |(l, _)| Value::Number(f64::from(l)))),
        ("column", pos.map_or(Value::Null, |(_, k)| Value::Number(f64::from(k)))),
    ])
}

fn count_line(problems: &[Problem], file: &str) -> String {
    let warnings = problems.iter().filter(|p| p.level == Level::Warning).count();
    let errors = problems.len() - warnings;
    let mut s = format!("{} in {file}", plural(errors, "problem"));
    if warnings > 0 {
        s.push_str(&format!(", {}", plural(warnings, "warning")));
    }
    s
}

/// Distinct Program names among the problems, in report order: all `build` knows of a Program
/// when the build is refused.
fn named_by_problems(problems: &[Problem]) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for p in problems {
        if !names.contains(&p.program) {
            names.push(p.program.clone());
        }
    }
    names
}

pub(crate) fn build_verb(args: &[&str], host: &dyn Host) -> Output {
    let p = match parse_args(args, "build") {
        Ok(p) => p,
        Err(o) => return o,
    };
    if p.help {
        return Output::ok(help::BUILD_HELP);
    }
    let [file] = p.words.as_slice() else {
        return Output::usage("usage: wb bench build <file> [--json]. See `wb bench build --help`.\n");
    };
    let text = match host.read_entry(file) {
        Ok(t) => t,
        Err(e) => return unreadable(file, &e, "build"),
    };
    let c = bench_check::check(file, &text, host);
    if !c.ok() {
        // The same rows `check` prints, so a script reads one format.
        let stdout = if p.json {
            crate::bench::findings_json(&c, host, &text, false)
        } else {
            findings_text(&c, host, &text, file)
        };
        return Output {
            stdout,
            stderr: format!(
                "`{file}` does not check, so it does not build. Fix the findings above; `wb bench check {file}` shows them again.\n"
            ),
            exit: Exit::No,
        };
    }
    match Program::build(&c, Budget::default()) {
        Ok(b) => {
            let names = b.program.programs();
            let warnings = b.warnings;
            if p.json {
                let rows = warnings.iter().map(|w| problem_json(&c, host, &text, w)).collect();
                return Output::ok(json_doc(true, &names, rows, None));
            }
            let mut s = problem_rows(&c, host, &text, &warnings);
            let what = if names.is_empty() {
                "no Programs".to_string()
            } else {
                format!("{} ({})", plural(names.len(), "Program"), names.join(", "))
            };
            s.push_str(&format!("built {file}: {what}"));
            if !warnings.is_empty() {
                s.push_str(&format!(", {}", plural(warnings.len(), "warning")));
            }
            s.push('\n');
            Output::ok(s)
        }
        Err(e) => build_failure(&c, host, &text, file, e, p.json, "wb bench build"),
    }
}

/// What a build that did not finish answers, as `wb bench build` prints it: the problems' rows, a
/// trap, or a data file the host cannot serve. `again` is the command that shows it again.
pub(crate) fn build_failure(
    c: &Checked,
    host: &dyn Host,
    text: &str,
    file: &str,
    e: BuildError,
    json: bool,
    again: &str,
) -> Output {
    match e {
        BuildError::Problems(ps) => {
            if json {
                let rows = ps.iter().map(|q| problem_json(c, host, text, q)).collect();
                let stdout = json_doc(false, &named_by_problems(&ps), rows, None);
                return Output {
                    stdout,
                    stderr: String::new(),
                    exit: Exit::No,
                };
            }
            Output {
                stdout: format!("{}{}\n", problem_rows(c, host, text, &ps), count_line(&ps, file)),
                stderr: String::new(),
                exit: Exit::No,
            }
        }
        BuildError::Run(RunError::Trap(t)) => {
            // a build trap keeps no counts of its own: the line names the place alone
            let mut o = trap_output(c, host, text, &t, None);
            if json {
                o.stdout = json_doc(false, &[], Vec::new(), Some(("trap", trap_json(c, host, text, &t))));
                o.stderr = String::new();
            }
            o
        }
        BuildError::Run(RunError::Internal(i)) => internal_output(c, host, text, i.file, i.span),
        BuildError::Run(RunError::DataFile { name, path, message }) => {
            let human = format!(
                "cannot build `{file}`: the data file for `{name}` ({path}) cannot be used: {message}. Fix the file or the declaration, then run `{again} {file}` again.\n"
            );
            if json {
                let err = Value::object([
                    ("kind", Value::string("data-file")),
                    ("name", Value::string(name)),
                    ("path", Value::string(path)),
                    ("message", Value::string(message)),
                ]);
                return Output {
                    stdout: json_doc(false, &[], Vec::new(), Some(("error", err))),
                    stderr: String::new(),
                    exit: Exit::No,
                };
            }
            Output::fail(Exit::No, human)
        }
        BuildError::Run(e) => Output::fail(Exit::Env, format!("cannot build `{file}`: {e:?}\n")),
    }
}
