//! What `wb check`, `wb play` and `wb show` share: reading a workbench file, building it, finding
//! its workbenches and composing them. The composition itself is `wb-workbench`'s; this chooses which
//! workbench and says what to do when one cannot be had.

use crate::bench::{diagnostic_rows, findings_json, findings_text, plural};
use crate::bench_build::{build_failure, problem_rows};
use crate::wb_args::Verb;
use crate::{Exit, Host, Output};
use bench_check::{Checked, FileDiagnostic};
use bench_eval::{Budget, Problem, Program};
use wb_base::Severity;
use wb_workbench::{Composition, compose, workbenches};

/// A file read and checked: its text (for line and column) and the checker's result.
pub(crate) struct Loaded {
    pub(crate) text: String,
    pub(crate) checked: Checked,
}

pub(crate) fn unreadable(path: &str, why: &str, verb: Verb) -> Output {
    let v = verb.name();
    Output::fail(
        Exit::Target,
        format!("cannot read `{path}`: {why}. Check the path, then run `wb {v} <file>` again.\n"),
    )
}

/// Reads and checks the file. One that does not check answers with the checker's rows (exit 1).
pub(crate) fn load(verb: Verb, file: &str, json: bool, host: &dyn Host) -> Result<Loaded, Output> {
    let text = host.read_entry(file).map_err(|e| unreadable(file, &e, verb))?;
    let checked = bench_check::check(file, &text, host);
    if checked.ok() {
        return Ok(Loaded { text, checked });
    }
    let stdout = if json {
        findings_json(&checked, host, &text, false)
    } else {
        findings_text(&checked, host, &text, file)
    };
    Err(Output {
        stdout,
        stderr: format!(
            "`{file}` does not check, so `wb {}` has no workbench to read. Fix the findings above; `wb bench check {file}` shows them again.\n",
            verb.name()
        ),
        exit: Exit::No,
    })
}

/// The workbenches a file holds, each composed.
pub(crate) struct Composed {
    /// Build-time warnings (a Program's `check` at `.warning`), shown before the composition's rows.
    pub(crate) warnings: Vec<Problem>,
    pub(crate) workbenches: Vec<(String, Composition)>,
    /// Every `Endpoint` the build made, as a log writes one (`[host.destination]`).
    pub(crate) destinations: Vec<wb_base::Value>,
    /// Why one of the built endpoints or secrets stops the Programs from running (`wb_run::refused_constant`).
    pub(crate) refused: Option<String>,
}

/// Which workbenches a verb asks for.
#[derive(Clone, Copy)]
pub(crate) enum Pick<'a> {
    /// The one named, or every one when none is named.
    NamedOrAll(Option<&'a str>),
    /// The one named, or the only one the file holds.
    One(Option<&'a str>),
    /// The one the log or record names.
    Exactly(&'a str),
}

fn listing(names: &[String]) -> String {
    names.join(", ")
}

/// Builds the file, finds its workbenches, and composes the ones `pick` chooses.
pub(crate) fn compose_file(
    verb: Verb,
    file: &str,
    loaded: &Loaded,
    pick: Pick,
    json: bool,
    host: &dyn Host,
) -> Result<Composed, Output> {
    let c = &loaded.checked;
    let mut built = match Program::build(c, Budget::default()) {
        Ok(b) => b,
        Err(e) => {
            return Err(build_failure(
                c,
                host,
                &loaded.text,
                file,
                e,
                json,
                &format!("wb {}", verb.name()),
            ));
        }
    };
    let names = workbenches(c, &built.program);
    if names.is_empty() {
        return Err(Output::fail(
            Exit::No,
            format!(
                "no workbench in `{file}`: a workbench file has `use workbench {{ Workbench }}` and a `pub let <name> = Workbench()` chain that `.part`s its parts. See reference/WORKBENCH.md (`[wb.file]`).\n"
            ),
        ));
    }
    let chosen: Vec<String> = match pick {
        Pick::NamedOrAll(None) => names.clone(),
        Pick::One(None) if names.len() == 1 => names.clone(),
        Pick::One(None) => {
            return Err(Output::usage(format!(
                "`{file}` holds {}: {}. Name one with --workbench <name>. See `wb {} --help`.\n",
                plural(names.len(), "workbench"),
                listing(&names),
                verb.name()
            )));
        }
        Pick::NamedOrAll(Some(n)) | Pick::One(Some(n)) | Pick::Exactly(n) => {
            if !names.iter().any(|x| x == n) {
                let via = if matches!(pick, Pick::Exactly(_)) {
                    "the log or record names"
                } else {
                    "--workbench names"
                };
                return Err(unknown(verb, file, n, via, &names, matches!(pick, Pick::Exactly(_))));
            }
            vec![n.to_string()]
        }
    };
    let workbenches = chosen
        .into_iter()
        .map(|n| {
            let composition = compose(c, &mut built.program, &n);
            (n, composition)
        })
        .collect();
    Ok(Composed {
        destinations: wb_run::destinations(c, &built.program),
        refused: wb_run::refused_constant(c, &built.program),
        warnings: built.warnings,
        workbenches,
    })
}

/// A name that is no workbench of the file: a usage error for a flag, N009 for a log or record.
fn unknown(verb: Verb, file: &str, name: &str, via: &str, names: &[String], from_data: bool) -> Output {
    let near = crate::help::near(name, &names.iter().map(String::as_str).collect::<Vec<_>>())
        .map_or(String::new(), |n| format!(" Did you mean `{n}`?"));
    let held = format!("`{file}` holds: {}.", listing(names));
    if from_data {
        Output::fail(
            Exit::No,
            format!(
                "N009 no workbench `{name}`: {held}{near} Fix the \"program\" the log names, or play the file's own.\n"
            ),
        )
    } else {
        Output::usage(format!(
            "no workbench `{name}`: {held}{near} (the name {via} is not one). See `wb {} --help`.\n",
            verb.name()
        ))
    }
}

/// The checker's own warnings: what the file passed its check with, and `wb bench check` shows.
pub(crate) fn file_warnings(c: &Checked) -> Vec<FileDiagnostic> {
    c.warnings().cloned().collect()
}

/// The rows for a composition's findings: `warnings` first (the build's, and the checker's own, which
/// belong to the file and so go with one workbench's rows only), then the composition's. Returns the
/// rows, the composition's errors and every warning shown.
pub(crate) fn finding_rows(
    c: &Checked,
    host: &dyn Host,
    text: &str,
    composition: &Composition,
    warnings: &[Problem],
    file_level: &[FileDiagnostic],
) -> (String, usize, usize) {
    let mut rows = diagnostic_rows(c, host, text, file_level);
    rows.push_str(&problem_rows(c, host, text, warnings));
    rows.push_str(&diagnostic_rows(c, host, text, &composition.diagnostics));
    let warns = composition
        .diagnostics
        .iter()
        .filter(|d| d.diagnostic.severity == Severity::Warning)
        .count();
    let errors = composition.diagnostics.len() - warns;
    (rows, errors, warns + file_level.len())
}

/// A workbench that does not compose: its findings (exit 1), as `wb check` prints them.
pub(crate) fn refused(
    verb: Verb,
    file: &str,
    name: &str,
    loaded: &Loaded,
    composed: &Composed,
    host: &dyn Host,
) -> Output {
    let (_, composition) = composed
        .workbenches
        .iter()
        .find(|(n, _)| n == name)
        .expect("composed above");
    let (rows, errors, warns) = finding_rows(
        &loaded.checked,
        host,
        &loaded.text,
        composition,
        &composed.warnings,
        &file_warnings(&loaded.checked),
    );
    let mut s = rows;
    s.push_str(&format!("{} in {file}", plural(errors, "finding")));
    if warns > 0 {
        s.push_str(&format!(", {}", plural(warns, "warning")));
    }
    s.push('\n');
    let what = if verb == Verb::Play { "play" } else { "show" };
    Output {
        stdout: s,
        stderr: format!(
            "workbench `{name}` in `{file}` does not compose, so it does not {what}. Fix the findings above; `wb check {file}` shows them again.\n"
        ),
        exit: Exit::No,
    }
}
