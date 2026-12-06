//! `wb bench ir` and `wb bench lir`: the compiler's stages as the printers' own text.
//!
//! Both print the whole lowered program of one entry function: the function and everything it
//! reaches, not one function alone. That is what the next stage compiles (a callee's cost is part
//! of the entry's, and the LIR carries the runtime and the specialized copies a reader cannot guess
//! from the source), and the printers are written for whole programs, so a single function would
//! need a printer of its own to drift from theirs. A `# f<N> <name>: ...` row per function leads,
//! so the local count (what sets a compiled frame's size) is one grep, not a count by eye.

use crate::bench::{findings_text, parse_args, unreadable};
use crate::help;
use crate::{Exit, Host, Output};
use bench_eval::{Budget, Program};
use wb_base::{Value, canonical};

/// Which stage a verb prints.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Stage {
    Ir,
    Lir,
}

impl Stage {
    fn word(self) -> &'static str {
        match self {
            Stage::Ir => "ir",
            Stage::Lir => "lir",
        }
    }
}

/// One function of the printed program.
struct Row {
    name: String,
    params: usize,
    locals: usize,
}

/// The program's text and one row per function, in the printer's order (`f<N>` is the index).
struct Printed {
    text: String,
    rows: Vec<Row>,
}

fn print_ir(c: &bench_check::Checked, func: &str) -> Result<Printed, String> {
    let ir = bench_ir::lower(c, &[func]).map_err(|e| e.to_string())?;
    let rows = ir
        .funcs
        .iter()
        .map(|f| Row {
            name: f.name.clone(),
            params: f.params.len(),
            locals: f.locals.len(),
        })
        .collect();
    Ok(Printed {
        text: bench_ir::print_program(&ir),
        rows,
    })
}

fn print_lir(c: &bench_check::Checked, func: &str) -> Result<Printed, String> {
    let ir = bench_ir::lower(c, &[func]).map_err(|e| e.to_string())?;
    let lir = bench_lir::lower::lower(&ir, &[func]).map_err(|e| e.to_string())?;
    let rows = lir
        .funcs
        .iter()
        .map(|f| Row {
            name: f.name.clone(),
            params: f.params as usize,
            locals: f.locals.len(),
        })
        .collect();
    Ok(Printed {
        text: bench_lir::print::print_program(&lir),
        rows,
    })
}

pub(crate) fn run(args: &[&str], host: &dyn Host, stage: Stage) -> Output {
    let verb = stage.word();
    let p = match parse_args(args, verb) {
        Ok(p) => p,
        Err(o) => return o,
    };
    if p.help {
        return Output::ok(match stage {
            Stage::Ir => help::IR_HELP,
            Stage::Lir => help::LIR_HELP,
        });
    }
    let [file, func] = p.words.as_slice() else {
        return Output::usage(format!(
            "usage: wb bench {verb} <file> <function> [--json]. See `wb bench {verb} --help`.\n"
        ));
    };
    let text = match host.read_entry(file) {
        Ok(t) => t,
        Err(e) => return unreadable(file, &e, verb),
    };
    let c = bench_check::check(file, &text, host);
    if !c.ok() {
        return Output {
            stdout: findings_text(&c, host, &text, file),
            stderr: format!(
                "`{file}` does not check, so it has no {verb}. Fix the findings above; `wb bench check {file}` shows them again.\n"
            ),
            exit: Exit::No,
        };
    }
    match Program::new(&c, Budget::default()) {
        Ok(prog) if prog.signature(func).is_some() => {}
        Ok(prog) => {
            let names = prog.functions().join(", ");
            return Output::usage(format!(
                "`{file}` has no function `{func}`. Its functions: {names}. See `wb bench {verb} --help`.\n"
            ));
        }
        Err(e) => return Output::fail(Exit::Env, format!("cannot start `{file}`: {e:?}\n")),
    }
    let printed = match stage {
        Stage::Ir => print_ir(&c, func),
        Stage::Lir => print_lir(&c, func),
    };
    let printed = match printed {
        Ok(p) => p,
        Err(why) => {
            return Output::fail(
                Exit::Env,
                format!(
                    "`wb bench {verb}` cannot lower `{func}`: {why}. `wb bench run {file} {func} --engine tree` still runs it.\n"
                ),
            );
        }
    };
    if p.json {
        let functions = printed
            .rows
            .iter()
            .enumerate()
            .map(|(i, r)| {
                Value::object([
                    ("id", Value::Number(i as f64)),
                    ("name", Value::string(r.name.clone())),
                    ("params", Value::Number(r.params as f64)),
                    ("locals", Value::Number(r.locals as f64)),
                ])
            })
            .collect();
        let body = Value::object([
            ("stage", Value::string(verb)),
            ("entry", Value::string(*func)),
            ("functions", Value::Array(functions)),
            ("text", Value::string(printed.text)),
        ]);
        return Output::ok(canonical(&body) + "\n");
    }
    let mut s = String::new();
    for (i, r) in printed.rows.iter().enumerate() {
        s.push_str(&format!(
            "# f{i} {}: {}, {}\n",
            r.name,
            crate::bench::plural(r.locals, "local"),
            crate::bench::plural(r.params, "param")
        ));
    }
    s.push('\n');
    s.push_str(&printed.text);
    Output::ok(s)
}
