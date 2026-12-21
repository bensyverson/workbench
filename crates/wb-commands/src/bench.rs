//! `wb bench check` and `wb bench run`.

use crate::bench_engines as engines;
use crate::help;
use crate::{Exit, Host, Output};
use bench_check::{Checked, FileId, UiEntryKind};
use bench_eval::json::{json_to_val, val_to_json};
use bench_eval::{Budget, Outcome, Program, RunError, Trap, TrapKind};
use wb_base::{OffsetMap, Span, Value, canonical, parse};

/// The flags and positional words of one verb.
pub(crate) struct Parsed<'a> {
    pub(crate) words: Vec<&'a str>,
    pub(crate) json: bool,
    deny_warnings: bool,
    pub(crate) help: bool,
    stats: bool,
    pub(crate) steps: Option<u64>,
    pub(crate) cap: Option<u64>,
    pub(crate) depth: Option<u32>,
    pub(crate) cells: Option<u64>,
    engine: Engine,
    out: Option<&'a str>,
    target: Option<&'a str>,
}

/// Which interpreter `wb bench run` uses.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Engine {
    /// bench-eval, the tree walker and the reference.
    Tree,
    /// The IR interpreter (lowering, then bench-ir's heap-frame interpreter).
    Ir,
    /// The LIR interpreter over the lowered memory form (any host).
    Lir,
    /// Compiled code through the host's instantiator (the page's wasm only).
    Wasm,
    /// Emitted C, built by the host's compiler and run as a child process.
    C,
}

pub(crate) fn parse_args<'a>(args: &[&'a str], verb: &str) -> Result<Parsed<'a>, Output> {
    let mut p = Parsed {
        words: Vec::new(),
        json: false,
        deny_warnings: false,
        help: false,
        stats: false,
        steps: None,
        cap: None,
        depth: None,
        cells: None,
        engine: Engine::Tree,
        out: None,
        target: None,
    };
    let mut it = args.iter().copied();
    while let Some(a) = it.next() {
        let mut number = |name: &str| -> Result<u64, Output> {
            let v = it
                .next()
                .ok_or_else(|| Output::usage(format!("`{name}` needs a number. See `wb bench {verb} --help`.\n")))?;
            v.parse::<u64>().map_err(|_| {
                Output::usage(format!(
                    "`{name} {v}`: expected a whole number. See `wb bench {verb} --help`.\n"
                ))
            })
        };
        match a {
            "--help" | "-h" => p.help = true,
            "--json" if matches!(verb, "check" | "build" | "ir" | "lir" | "at" | "run") => p.json = true,
            "--stats" if verb == "run" => p.stats = true,
            "--deny-warnings" if verb == "check" => p.deny_warnings = true,
            "--target" if verb == "check" => {
                p.target = Some(
                    it.next()
                        .ok_or_else(|| Output::usage("`--target` needs a value. See `wb bench check --help`.\n"))?,
                );
            }
            "--steps" if matches!(verb, "run" | "trace") => p.steps = Some(number("--steps")?),
            "--cap" if verb == "trace" => p.cap = Some(number("--cap")?),
            "--depth" if matches!(verb, "run" | "trace") => {
                p.depth = Some(number("--depth")?.min(u32::MAX as u64) as u32)
            }
            "--cells" if matches!(verb, "run" | "trace") => p.cells = Some(number("--cells")?),
            "--out" if verb == "run" => {
                p.out = Some(
                    it.next()
                        .ok_or_else(|| Output::usage("`--out` needs a file. See `wb bench run --help`.\n"))?,
                );
            }
            "--engine" if verb == "run" => {
                p.engine = match it.next() {
                    Some("tree") => Engine::Tree,
                    Some("ir") => Engine::Ir,
                    Some("lir") => Engine::Lir,
                    Some("wasm") => Engine::Wasm,
                    Some("c") => Engine::C,
                    other => {
                        return Err(Output::usage(format!(
                            "`--engine {}`: expected `tree`, `ir`, `lir`, `wasm` or `c`. See `wb bench run --help`.\n",
                            other.unwrap_or("")
                        )));
                    }
                }
            }
            f if f.starts_with("--") && f.len() > 2 => {
                return Err(Output::usage(format!(
                    "`{f}` is not a flag of `wb bench {verb}`. See `wb bench {verb} --help`.\n"
                )));
            }
            w => p.words.push(w),
        }
    }
    Ok(p)
}

pub(crate) fn unreadable(path: &str, why: &str, verb: &str) -> Output {
    Output::fail(
        Exit::Target,
        format!("cannot read `{path}`: {why}. Check the path, then run `wb bench {verb} <file>` again.\n"),
    )
}

/// The source text of a file of the program, for line and column.
pub(crate) fn text_of(c: &Checked, host: &dyn Host, entry: &str, file: FileId) -> Option<String> {
    if file.0 == 0 {
        return Some(entry.to_string());
    }
    let f = c.file(file);
    // A package built into `wb` has no file on disk, so its text is the checked one.
    if f.pkg.as_deref().is_some_and(bench_check::is_builtin_package) {
        return Some(f.text.clone());
    }
    let path = &f.path;
    // A manifest package's file is named relative to its package (`scene.bench`), which is no path
    // the host's `file` could read.
    let of_package = f.pkg.as_deref().and_then(|p| host.package_file(p, path));
    of_package.or_else(|| host.file(path)).or_else(|| host.package(path))
}

/// The name a finding shows for a file: the path as the person typed it for the entry, and for a manifest package's
/// file its place on disk (`packages/<name>/<file>` from the working folder), so a Program and a package module of one
/// name tell apart.
pub(crate) fn shown_path(c: &Checked, host: &dyn Host, file: FileId) -> String {
    let f = c.file(file);
    match f.pkg.as_deref() {
        Some(pkg) => {
            let dir = host.package_dir(pkg).unwrap_or_else(|| format!("packages/{pkg}"));
            format!("{}/{}", dir.trim_end_matches('/'), f.path)
        }
        None => f.path.clone(),
    }
}

pub(crate) fn place(c: &Checked, host: &dyn Host, entry: &str, file: FileId, span: Span) -> String {
    let path = shown_path(c, host, file);
    let pos = text_of(c, host, entry, file).and_then(|t| OffsetMap::new(&t).position(span.start));
    match pos {
        Some(p) => format!("{path}:{}:{}", p.line, p.column + 1),
        None => format!("{path}:@{}", span.start),
    }
}

pub(crate) fn plural(n: usize, word: &str) -> String {
    format!("{n} {word}{}", if n == 1 { "" } else { "s" })
}

/// One row per finding, errors and warnings alike.
fn finding_rows(c: &Checked, host: &dyn Host, entry: &str) -> String {
    diagnostic_rows(c, host, entry, &c.diagnostics)
}

/// One row per diagnostic of `diagnostics`, which name files of `c`: the checker's own, or a
/// composition's.
pub(crate) fn diagnostic_rows(
    c: &Checked,
    host: &dyn Host,
    entry: &str,
    diagnostics: &[bench_check::FileDiagnostic],
) -> String {
    let mut s = String::new();
    for d in diagnostics {
        let at = place(c, host, entry, d.file, d.diagnostic.range);
        s.push_str(&format!("{at} {} {}\n", d.diagnostic.code, d.diagnostic.message));
        if !d.diagnostic.tip.is_empty() {
            s.push_str(&format!("  tip: {}\n", d.diagnostic.tip));
        }
    }
    s
}

/// The rows and a count line. The error rows have always been `finding`s; warnings are counted
/// beside them.
pub(crate) fn findings_text(c: &Checked, host: &dyn Host, entry: &str, file: &str) -> String {
    let mut s = finding_rows(c, host, entry);
    let warnings = c.warnings().count();
    let errors = c.diagnostics.len() - warnings;
    s.push_str(&format!("{} in {file}", plural(errors, "finding")));
    if warnings > 0 {
        s.push_str(&format!(", {}", plural(warnings, "warning")));
    }
    s.push('\n');
    s
}

pub(crate) fn findings_json(c: &Checked, host: &dyn Host, entry: &str, ok: bool) -> String {
    canonical(&Value::object([
        ("ok", Value::Bool(ok)),
        ("diagnostics", diagnostics_json(c, host, entry, &c.diagnostics)),
    ])) + "\n"
}

/// `wb-base`'s diagnostic shape for each of `diagnostics`, with its `file`.
pub(crate) fn diagnostics_json(
    c: &Checked,
    host: &dyn Host,
    entry: &str,
    diagnostics: &[bench_check::FileDiagnostic],
) -> Value {
    Value::Array(
        diagnostics
            .iter()
            .map(|d| {
                let map = OffsetMap::new(&text_of(c, host, entry, d.file).unwrap_or_default());
                let mut v = d.diagnostic.to_json_with_applicability(&map).unwrap_or(Value::Null);
                if let Value::Object(o) = &mut v {
                    o.insert("file".to_string(), Value::string(shown_path(c, host, d.file)));
                }
                v
            })
            .collect(),
    )
}

pub(crate) fn check_verb(args: &[&str], host: &dyn Host) -> Output {
    let p = match parse_args(args, "check") {
        Ok(p) => p,
        Err(o) => return o,
    };
    if p.help {
        return Output::ok(help::bench_check_help());
    }
    let [file] = p.words.as_slice() else {
        return Output::usage(
            "usage: wb bench check <file> [--json] [--deny-warnings] [--target PROFILE]. See `wb bench check --help`.\n",
        );
    };
    let text = match host.read_entry(file) {
        Ok(t) => t,
        Err(e) => return unreadable(file, &e, "check"),
    };
    let mut c = bench_check::check(file, &text, host);
    // The `gpu` slot check runs on a file that checks clean, and joins its findings to the checker's.
    let gpu = crate::gpu_check::gpu_findings(&c);
    if !gpu.is_empty() {
        c.diagnostics.extend(gpu);
        c.diagnostics.sort_by_key(|d| (d.file.0, d.diagnostic.range.start));
    }
    // The lowering warning: a Program the checker accepts and the compiler refuses says so here,
    // instead of falling silent onto the tree walker at run time.
    let lowering = crate::lowering_check::lowering_warnings(&c);
    if !lowering.is_empty() {
        c.diagnostics.extend(lowering);
        c.diagnostics.sort_by_key(|d| (d.file.0, d.diagnostic.range.start));
    }
    // `--target` holds the file's Program's run to a profile: the same check the esp32 export
    // runs before it writes, so its findings join the checker's and print and count as they do there.
    if let Some(name) = p.target
        && c.ok()
    {
        let Some(profile) = bench_ir::profile(name) else {
            let known: Vec<&str> = bench_ir::profiles().iter().map(|p| p.name).collect();
            return Output::usage(format!(
                "`--target {name}`: no such profile. The profiles are: {}.\n",
                known.join(", ")
            ));
        };
        let programs = programs_of(&c);
        let list = programs.iter().map(|n| format!("`{n}`")).collect::<Vec<_>>().join(", ");
        match programs.as_slice() {
            [program] => {
                let t = crate::target_check::check_parts(&c, host, &[program], &[profile]);
                if !t.diagnostics.is_empty() {
                    c.diagnostics.extend(t.diagnostics);
                    c.diagnostics.sort_by_key(|d| (d.file.0, d.diagnostic.range.start));
                }
            }
            [] => {
                return Output::usage(format!(
                    "`{file}` holds no Program: `--target` holds one Program's run to a profile.\n"
                ));
            }
            _ => {
                return Output::usage(format!(
                    "`{file}` holds more than one Program ({list}): `--target` holds one Program's run to a profile; for a workbench, `wb check {file} --target <profile>` checks its parts.\n"
                ));
            }
        }
    }
    // The book beside the file: its findings count with the checker's.
    // A missing Quick Start is `wb check`'s warning, not this verb's: a file that is no workbench has no book to write.
    let book = if c.ok() {
        crate::book_check::check(file, &c, host, false, None)
    } else {
        None
    };
    let (book_errors, book_warnings) = book.as_ref().map_or((0, 0), |b| (b.errors, b.warnings));
    let warnings = c.warnings().count() + book_warnings;
    // Warnings are findings only when asked (`--deny-warnings`); errors always are.
    let ok = c.ok() && book_errors == 0 && !(p.deny_warnings && warnings > 0);
    let stdout = if p.json {
        crate::book_check::with_book_json(findings_json(&c, host, &text, ok), book.as_ref())
    } else if c.diagnostics.is_empty() && book.as_ref().is_none_or(|b| b.rows.is_empty()) {
        format!("ok {file}\n")
    } else {
        let rows = format!(
            "{}{}",
            finding_rows(&c, host, &text),
            book.as_ref().map_or("", |b| b.rows.as_str())
        );
        if ok {
            // Only advice: the rows, then `ok`, so the first word says the program checks.
            format!("{rows}ok {file}, {}\n", plural(warnings, "warning"))
        } else {
            let errors = c.diagnostics.len() - c.warnings().count() + book_errors;
            let mut s = format!("{rows}{} in {file}", plural(errors, "finding"));
            if warnings > 0 {
                s.push_str(&format!(", {}", plural(warnings, "warning")));
            }
            s + "\n"
        }
    };
    let exit = if ok { Exit::Ok } else { Exit::No };
    Output {
        stdout,
        stderr: String::new(),
        exit,
    }
}

/// The Programs the entry file holds, in declaration order: its top-level `let`s whose value is a
/// language's root. `--target` holds one of them to a profile; a workbench file's parts and
/// workbench all count, so a file of several says so rather than picking one.
fn programs_of(c: &Checked) -> Vec<String> {
    let Some(entry) = c.files.first() else {
        return Vec::new();
    };
    (0..entry.decls.len() as u32)
        .filter_map(|i| {
            let d = bench_check::DeclRef {
                file: FileId(0),
                index: i,
            };
            wb_host::language_of(c, d)?;
            c.decl_name(d).map(str::to_string)
        })
        .collect()
}
pub(crate) fn trap_output(c: &Checked, host: &dyn Host, entry: &str, t: &Trap, spent: Option<(u64, u64)>) -> Output {
    let at = place(c, host, entry, t.file, t.span);
    let exit = match t.kind {
        TrapKind::Steps | TrapKind::Depth | TrapKind::Cells => Exit::Conflict,
        _ => Exit::No,
    };
    // A budget trap the run counted names what it spent, against the budget in force; a trap of
    // another kind, or one whose counts no engine keeps, says only what and where.
    let spent = match spent {
        Some((used, budget)) => format!(" (spent {} of {})", grouped(used), grouped(budget)),
        None => String::new(),
    };
    Output::fail(
        exit,
        format!("trap {}: {} at {at}{spent}\n", t.kind.code(), t.kind.message()),
    )
}

/// What a budget trap spent, against the budget in force: the steps or cells the run counted when
/// it stopped. A trap of another kind names no count.
fn spent_of(t: &Trap, counts: bench_rt::Counts, budget: Budget) -> Option<(u64, u64)> {
    match t.kind {
        TrapKind::Steps => Some((counts.steps, budget.steps)),
        TrapKind::Cells => Some((counts.cells, budget.cells)),
        _ => None,
    }
}

/// `1234567` as `1,234,567`: a count reads against a budget at a glance.
fn grouped(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

/// The `--stats` line: what the call used, against the budgets in force.
fn stats_line(counts: bench_rt::Counts, budget: Budget) -> String {
    format!(
        "steps {} of {} \u{00b7} cells {} of {}\n",
        grouped(counts.steps),
        grouped(budget.steps),
        grouped(counts.cells),
        grouped(budget.cells)
    )
}

/// What the run verb's flags ask of a finished call: `--json` wraps the result with the two
/// counts, `--stats` prints one stderr line after a successful run; and the budget in force,
/// which a budget trap's spent count names itself against.
struct Ask {
    json: bool,
    stats: bool,
    budget: Budget,
}

/// The interpreter met a tree shape it does not run: a kit bug, exit 5, never a Bench trap.
pub(crate) fn internal_output(c: &Checked, host: &dyn Host, entry: &str, file: FileId, span: Span) -> Output {
    let at = place(c, host, entry, file, span);
    Output::fail(
        Exit::Env,
        format!(
            "internal error at {at}: the interpreter does not run this form. This is a kit bug, not a problem in the program; please report it.\n"
        ),
    )
}

/// A result JSON cannot hold (nested deeper than its reader accepts): a limit, like a budget.
fn no_json(why: &str) -> Output {
    Output::fail(Exit::Conflict, format!("the result has no JSON form: {why}.\n"))
}

/// One call on the IR interpreter: lowers `func` and what it reaches, then runs it. A form
/// lowering does not lower yet is answered here (exit 5), not as a Bench result. The call's result
/// and what it counted.
fn run_ir(
    c: &Checked,
    func: &str,
    vals: Vec<bench_eval::Val>,
    budget: Budget,
) -> Result<(Result<Outcome, RunError>, bench_rt::Counts), Output> {
    let refuse = |why: String| {
        Output::fail(
            Exit::Env,
            format!("`--engine ir` cannot run `{func}`: {why}. Run it with `--engine tree`.\n"),
        )
    };
    let prog = bench_ir::lower(c, &[func]).map_err(|e| refuse(e.to_string()))?;
    if let Some(f) = bench_ir::verify(&prog).first() {
        return Err(Output::fail(
            Exit::Env,
            format!(
                "internal error: the lowered program fails its own verifier ({f}). This is a kit bug; please report it.\n"
            ),
        ));
    }
    let mut it = bench_ir::interp::Interp::new(&prog)
        .map_err(|_| refuse("a literal does not fit its type".to_string()))?
        .with_checked(c);
    let ex = it.execute(func, vals, budget);
    Ok((ex.result, ex.counts))
}

/// The arguments of a call from its JSON array text: one value per parameter, as the function's types read them. A
/// malformed array or a count the signature does not take is a usage error.
pub(crate) fn call_args(
    c: &Checked,
    func: &str,
    sig: &bench_eval::Signature,
    json: Option<&str>,
) -> Result<Vec<bench_eval::Val>, Output> {
    let given: Vec<Value> = match json {
        None => Vec::new(),
        Some(j) => match parse(j) {
            Ok(Value::Array(a)) => a,
            Ok(_) => {
                return Err(Output::usage(
                    "the arguments must be a JSON array, one item per parameter, e.g. '[1, 2]'.\n",
                ));
            }
            Err(e) => {
                return Err(Output::usage(format!(
                    "the arguments are not JSON ({e:?}). Pass an array, e.g. '[1, 2]'.\n"
                )));
            }
        },
    };
    if given.len() < sig.required || given.len() > sig.params.len() {
        let n = sig.params.len();
        return Err(Output::usage(format!(
            "`{func}` takes {n} argument{}, got {}. Pass them as a JSON array.\n",
            if n == 1 { "" } else { "s" },
            given.len()
        )));
    }
    let mut vals = Vec::new();
    for (g, (name, ty)) in given.iter().zip(&sig.params) {
        match json_to_val(c, *ty, g) {
            Ok(v) => vals.push(v),
            Err(e) => return Err(Output::usage(format!("argument `{name}`: {e}.\n"))),
        }
    }
    Ok(vals)
}

pub(crate) fn run_verb(args: &[&str], host: &dyn Host) -> Output {
    let p = match parse_args(args, "run") {
        Ok(p) => p,
        Err(o) => return o,
    };
    if p.help {
        return Output::ok(help::RUN_HELP);
    }
    let (file, func, json) = match p.words.as_slice() {
        [f, n] => (*f, *n, None),
        [f, n, _, _] | [f, n, _, _, _] if n.starts_with("ui:") => (*f, *n, None),
        [f, n, j] => (*f, *n, Some(*j)),
        _ => {
            return Output::usage("usage: wb bench run <file> <function> [<json args>]. See `wb bench run --help`.\n");
        }
    };
    // A `ui:` entry answers with a view's nodes as JSON, never a `String` or `Bytes`, so `--out`
    // has nothing to write: refuse it before the file is read and the entry runs.
    if func.starts_with("ui:") && p.out.is_some() {
        return Output::usage(format!(
            "`--out` writes the raw bytes of a `String` or `Bytes` result; `{func}` answers with a view's nodes as JSON, never a `String` or `Bytes`. Run it without `--out`.\n"
        ));
    }
    // `--json` answers with one object on stdout; `--out` writes the result's bytes to a file and
    // prints a note there. The two disagree about what stdout holds: refuse them together before
    // the file is read.
    if p.json && p.out.is_some() {
        return Output::usage(
            "`--json` prints the result and the counts it made as one JSON object on stdout; `--out` writes the result's raw bytes to a file and prints a note. Pass one or the other.\n",
        );
    }
    let text = match host.read_entry(file) {
        Ok(t) => t,
        Err(e) => return unreadable(file, &e, "run"),
    };
    let c = bench_check::check(file, &text, host);
    if !c.ok() {
        return Output {
            stdout: findings_text(&c, host, &text, file),
            stderr: format!(
                "`{file}` does not check, so it does not run. Fix the findings above; `wb bench check {file}` shows them again.\n"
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
    let ask = Ask {
        json: p.json,
        stats: p.stats,
        budget,
    };
    let mut program = match Program::new(&c, budget) {
        Ok(p) => p,
        // A trap while the top-level `let`s build has no counts of its own: `Program::new` keeps
        // none when it stops, so the line names the place alone.
        Err(RunError::Trap(t)) => return trap_output(&c, host, &text, &t, None),
        Err(RunError::Internal(i)) => return internal_output(&c, host, &text, i.file, i.span),
        Err(e) => return Output::fail(Exit::Env, format!("cannot start `{file}`: {e:?}\n")),
    };
    if let Some(entry) = func.strip_prefix("ui:") {
        return run_ui(&c, host, &text, &mut program, entry, &p.words[2..], &ask);
    }
    let Some(sig) = program.signature(func) else {
        let names = program.functions().join(", ");
        return Output::usage(format!("`{file}` has no function `{func}`. Its functions: {names}.\n"));
    };
    let vals = match call_args(&c, func, &sig, json) {
        Ok(v) => v,
        Err(o) => return o,
    };
    let mut note = String::new();
    // Each engine answers with the call's result and what it counted; the counts are also what a
    // trap spent, and every engine counts a step the same way (the parity suites hold it).
    let (ran, counts) = match p.engine {
        Engine::Tree => {
            let r = program.call(func, vals);
            (r, program.counts())
        }
        Engine::Ir => match run_ir(&c, func, vals, budget) {
            Ok((r, n)) => (r, n),
            Err(o) => return o,
        },
        Engine::Lir => match engines::run_lir(&c, func, vals, budget) {
            Ok((r, n)) => (r, n),
            Err(o) => return o,
        },
        Engine::C => match engines::run_c(&c, func, vals, budget, host) {
            Ok((r, n)) => (r, n),
            Err(o) => return o,
        },
        Engine::Wasm => match engines::run_wasm(&c, func, vals, budget, host) {
            Ok((r, n, w)) => {
                note = w;
                (r, n)
            }
            Err(o) => return o,
        },
    };
    let report = Report {
        c: &c,
        host,
        text: &text,
        func,
        ret: sig.ret,
        fails: &sig.fails,
    };
    let mut out = finish(ran, report, p.out, &ask, counts);
    out.stderr.push_str(&note);
    out
}

/// `wb bench run <file> ui:<entry> <state function> <program> [<view function>]`: a view, panel or
/// frame extent (`ui:frame:<F>`) of the file's `ui` block called as a host calls it (`[ui.view]`, `[ui.frame]`):
/// with the state a zero-argument function gives, a Program of the file, and for a view or panel a
/// `View` a zero-argument function gives; the nodes as JSON.
fn run_ui(
    c: &Checked,
    host: &dyn Host,
    text: &str,
    program: &mut Program,
    entry: &str,
    words: &[&str],
    ask: &Ask,
) -> Output {
    // A frame shares its name with the views that draw in it: `ui:frame:<F>` is the frame's.
    let (entry, want_frame) = match entry.strip_prefix("frame:") {
        Some(f) => (f, true),
        None => (entry, false),
    };
    // a Program names the language its entries are looked up in: another package's view of the same name is not it
    let root = words.get(1).and_then(|w| program.root_of(w));
    let mut items = program.ui_items();
    if let Some(root) = root {
        items.retain(|i| i.root == root);
    }
    let callable = |i: &&bench_eval::UiItem| match i.entry.kind {
        UiEntryKind::Frame => want_frame,
        UiEntryKind::View | UiEntryKind::Panel => !want_frame,
        _ => false,
    };
    let Some(item) = items.iter().filter(callable).find(|i| i.entry.name == entry) else {
        let names: Vec<String> = items
            .iter()
            .filter(|i| i.entry.sig.is_some() && i.entry.kind != UiEntryKind::Preview)
            .map(|i| match i.entry.kind {
                UiEntryKind::Frame => format!("frame:{}", i.entry.name),
                _ => i.entry.name.clone(),
            })
            .collect();
        return Output::usage(format!(
            "the `ui` block has no view, panel or frame `{entry}`. Its entries: {}.\n",
            names.join(", ")
        ));
    };
    let (kind, ret, fails) = (
        item.entry.kind,
        item.entry.sig.as_ref().map_or(bench_check::ty::UNIT, |s| s.ret),
        item.entry.sig.as_ref().map_or(bench_check::Fails::No, |s| s.fails),
    );
    let want = if kind == UiEntryKind::Frame { 2 } else { 3 };
    if words.len() != want {
        return Output::usage(format!(
            "`ui:{entry}` takes {} words after it: a state function, a Program{}.\n",
            want,
            if want == 3 { " and a View function" } else { "" }
        ));
    }
    let mut args = Vec::new();
    for (i, w) in words.iter().enumerate() {
        let v = if i == 1 {
            program.program_value(w).cloned()
        } else {
            match program.call(w, Vec::new()) {
                Ok(Outcome::Value(v)) => Some(v),
                _ => None,
            }
        };
        match v {
            Some(v) => args.push(v),
            None => {
                return Output::usage(format!(
                    "`{w}` is no {} of the file.\n",
                    if i == 1 { "Program" } else { "zero-argument function" }
                ));
            }
        }
    }
    let ran = program.call_ui(item.root, kind, entry, args);
    // the call starts its counts over, so what the meter holds is the entry's own
    let counts = program.counts();
    let report = Report {
        c,
        host,
        text,
        func: entry,
        ret,
        fails: &fails,
    };
    // `None` for out is safe: `run_verb` refuses `--out` on a `ui:` entry before it runs
    finish(ran, report, None, ask, counts)
}

/// What a finished call reports against: the checked file and its host, for places and messages.
struct Report<'a> {
    c: &'a Checked,
    host: &'a dyn Host,
    text: &'a str,
    func: &'a str,
    ret: bench_check::ty::TyId,
    fails: &'a bench_check::Fails,
}

/// The answer for a finished call. `out` is `--out <file>`: a `String` or `Bytes` result's raw bytes go
/// to the file and the result is not also printed; another result type is a usage error, and a failed
/// call or a trap writes nothing. `ask` carries `--json` (the result and the counts in one object)
/// and `--stats` (one stderr line after a successful run); `counts` is what the call made.
fn finish(ran: Result<Outcome, RunError>, r: Report, out: Option<&str>, ask: &Ask, counts: bench_rt::Counts) -> Output {
    let mut fin = match ran {
        Ok(Outcome::Value(v)) => match out {
            Some(path) => write_out(r, path, &v),
            None => match val_to_json(r.c, r.ret, &v) {
                Ok(j) => Output::ok(canonical(&envelope(j, ask, counts, "result", false)) + "\n"),
                Err(e) => no_json(&e),
            },
        },
        Ok(Outcome::Failed(v)) => {
            let ty = r
                .fails
                .payload(bench_check::ty::STRING)
                .unwrap_or(bench_check::ty::STRING);
            let j = match val_to_json(r.c, ty, &v) {
                Ok(j) => j,
                Err(e) => return no_json(&e),
            };
            let body = envelope(j, ask, counts, "failed", true);
            Output {
                stdout: canonical(&body) + "\n",
                stderr: String::new(),
                exit: Exit::No,
            }
        }
        Err(RunError::Trap(t)) => trap_output(r.c, r.host, r.text, &t, spent_of(&t, counts, ask.budget)),
        Err(RunError::Internal(i)) => internal_output(r.c, r.host, r.text, i.file, i.span),
        Err(e) => Output::fail(Exit::Env, format!("cannot run `{}`: {e:?}\n", r.func)),
    };
    // `--stats` answers a successful run with one line on stderr; a failed call, a trap and an
    // error are no successful run.
    if ask.stats && fin.exit == Exit::Ok {
        fin.stderr.push_str(&stats_line(counts, ask.budget));
    }
    fin
}

/// The `--json` body: the value or failure under `key`, and with `--json` the two counts the
/// call made beside it. `wrap` says the body is an object even without `--json`: a failed call has
/// always printed `{"failed": ...}`; a value has always printed alone.
fn envelope(v: Value, ask: &Ask, counts: bench_rt::Counts, key: &str, wrap: bool) -> Value {
    if !ask.json && !wrap {
        return v;
    }
    let mut fields = vec![(key, v)];
    if ask.json {
        fields.push(("steps", Value::Number(counts.steps as f64)));
        fields.push(("cells", Value::Number(counts.cells as f64)));
    }
    Value::object(fields)
}

/// `--out <file>`: the result's raw bytes (a `String` as its UTF-8 text, `Bytes` as itself) to the file.
fn write_out(r: Report, path: &str, v: &bench_eval::Val) -> Output {
    let bytes = match v {
        bench_eval::Val::Str(s) => s.as_bytes(),
        bench_eval::Val::Bytes(b) => b,
        _ => {
            return Output::usage(format!(
                "`--out` writes the raw bytes of a `String` or `Bytes` result; `{}` returns {}. Run it without `--out`, or return `String` or `Bytes`.\n",
                r.func,
                r.c.types.show(r.ret)
            ));
        }
    };
    match r.host.write_file(path, bytes) {
        Ok(()) => Output::ok(format!("wrote {path}\n")),
        Err(e) => Output::fail(Exit::Target, format!("cannot write `{path}`: {e}.\n")),
    }
}
