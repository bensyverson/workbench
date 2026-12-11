//! `wb bench trace <file> <function> [<json args>]`: one call stepped on the IR interpreter and printed as rows, one per
//! node that ran (the library is [`crate::debugger`], the page's Debugger pane reads the same steps).

use crate::bench::{call_args, findings_text, parse_args, text_of, trap_output, unreadable};
use crate::debugger::{End, MAX_STEPS, Step, Trace, trace_call};
use crate::help;
use crate::{Exit, Host, Output};
use bench_check::FileId;
use bench_eval::{Budget, Program, RunError};

/// How many characters of a step's source a row shows.
const SNIPPET: usize = 60;

fn snippet(s: &Step) -> String {
    let one: String = s.text.split_whitespace().collect::<Vec<_>>().join(" ");
    if one.chars().count() > SNIPPET {
        let cut: String = one.chars().take(SNIPPET).collect();
        format!("{cut}...")
    } else {
        one
    }
}

fn row(n: usize, file: &str, s: &Step) -> String {
    let mut r = format!(
        "{n:>5}  {}{}  {} {file}:{}:{}  {}",
        "  ".repeat(s.depth.saturating_sub(1)),
        s.kind.word(),
        s.func,
        s.line,
        s.column,
        snippet(s)
    );
    if let Some(v) = &s.value {
        r.push_str(&format!("  = {v}"));
    }
    if !s.locals.is_empty() {
        let set: Vec<String> = s.locals.iter().map(|(n, v)| format!("{n} = {v}")).collect();
        r.push_str(&format!("  [{}]", set.join(", ")));
    }
    r
}

fn header(file: &str, func: &str, t: &Trace) -> String {
    let cut = if t.truncated() {
        format!(", cut: {} ran in all", t.total)
    } else {
        String::new()
    };
    format!("trace {file} {func}: {} steps (cap {}{cut})\n", t.steps.len(), t.cap)
}

pub(crate) fn trace_verb(args: &[&str], host: &dyn Host) -> Output {
    let p = match parse_args(args, "trace") {
        Ok(p) => p,
        Err(o) => return o,
    };
    if p.help {
        return Output::ok(help::TRACE_HELP);
    }
    let (file, func, json) = match p.words.as_slice() {
        [f, n] => (*f, *n, None),
        [f, n, j] => (*f, *n, Some(*j)),
        _ => {
            return Output::usage(
                "usage: wb bench trace <file> <function> [<json args>] [--cap N]. See `wb bench trace --help`.\n",
            );
        }
    };
    let text = match host.read_entry(file) {
        Ok(t) => t,
        Err(e) => return unreadable(file, &e, "trace"),
    };
    let c = bench_check::check(file, &text, host);
    if !c.ok() {
        return Output {
            stdout: findings_text(&c, host, &text, file),
            stderr: format!(
                "`{file}` does not check, so it does not trace. Fix the findings above; `wb bench check {file}` shows them again.\n"
            ),
            exit: Exit::No,
        };
    }
    let defaults = Budget::default();
    let budget = Budget {
        steps: p.steps.unwrap_or(defaults.steps),
        depth: p.depth.unwrap_or(defaults.depth),
        cells: p.cells.unwrap_or(defaults.cells),
    };
    let cap = p.cap.map_or(MAX_STEPS, |n| n as usize);
    let sig = match Program::new(&c, budget) {
        Ok(program) => match program.signature(func) {
            Some(s) => s,
            None => {
                let names = program.functions().join(", ");
                return Output::usage(format!("`{file}` has no function `{func}`. Its functions: {names}.\n"));
            }
        },
        Err(RunError::Trap(t)) => return trap_output(&c, host, &text, &t, None),
        Err(e) => return Output::fail(Exit::Env, format!("cannot start `{file}`: {e:?}\n")),
    };
    let vals = match call_args(&c, func, &sig, json) {
        Ok(v) => v,
        Err(o) => return o,
    };
    let texts = |f: u32| text_of(&c, host, &text, FileId(f));
    let t = match trace_call(&c, func, vals, budget, cap, &texts) {
        Ok(t) => t,
        Err(why) => {
            return Output::fail(
                Exit::Env,
                format!("cannot trace `{func}`: {why}. `wb bench run {file} {func}` runs it on the tree walker.\n"),
            );
        }
    };
    let mut s = header(file, func, &t);
    for (i, step) in t.steps.iter().enumerate() {
        // the entry is named as the person gave it; another file by its path in the checked program
        let own = if step.file == 0 {
            file.to_string()
        } else {
            crate::bench::shown_path(&c, host, FileId(step.file))
        };
        s.push_str(&row(i + 1, &own, step));
        s.push('\n');
    }
    match &t.end {
        End::Value(v) => {
            s.push_str(&format!("result {v}\n"));
            Output::ok(s)
        }
        End::Failed(v) => {
            s.push_str(&format!("failed {v}\n"));
            Output {
                stdout: s,
                stderr: String::new(),
                exit: Exit::No,
            }
        }
        End::Trap(trap) => {
            // the tracer counts its own nodes, not the engine's meter: the line names the place alone
            let mut o = trap_output(&c, host, &text, trap, None);
            o.stdout = s;
            o
        }
    }
}
