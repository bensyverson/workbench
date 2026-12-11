#![allow(dead_code)]
//! Running one program through both engines, and the corpus of programs bench-eval's tests hold.

use bench_check::{Checked, check_source};
use bench_ir::interp::Interp;
use bench_ir::{LowerError, Program, lower, verify};
use bench_rt::{Budget, Engine, Execution, Outcome, RunError};
use std::path::Path;

pub fn checked(src: &str) -> Checked {
    let full = format!("bench 1\n{src}\n");
    let c = check_source(&full);
    assert!(c.ok(), "does not check: {:?}\n{full}", c.diagnostics);
    c
}

/// Lowers and verifies `entry`; the verifier's findings fail the test.
pub fn lowered(c: &Checked, entry: &str) -> Result<Program, LowerError> {
    let p = lower(c, &[entry])?;
    let found = verify(&p);
    assert!(
        found.is_empty(),
        "verifier: {:?}\n{}",
        found.iter().map(|f| f.to_string()).collect::<Vec<_>>(),
        bench_ir::print_program(&p)
    );
    Ok(p)
}

/// The tree walker's run.
pub fn tree(c: &Checked, entry: &str, args: Vec<bench_rt::Val>, budget: Budget) -> Execution {
    match bench_eval::Program::new(c, budget) {
        Ok(mut p) => p.execute(entry, args, budget),
        Err(e) => Execution {
            result: Err(e),
            counts: Default::default(),
        },
    }
}

/// The IR interpreter's run, on this thread.
pub fn ir(c: &Checked, p: &Program, entry: &str, args: Vec<bench_rt::Val>, budget: Budget) -> Execution {
    let mut it = Interp::new(p).expect("builds").with_checked(c);
    it.execute(entry, args, budget)
}

/// The IR interpreter's run, with how many times a change copied a value another holder shared.
pub fn ir_copies(c: &Checked, p: &Program, entry: &str, budget: Budget) -> (Execution, u64) {
    let mut it = Interp::new(p).expect("builds").with_checked(c);
    let ex = it.execute(entry, Vec::new(), budget);
    (ex, it.copies())
}

/// The IR interpreter's run, with how many tasks it ran (a core body's work included).
pub fn ir_operations(c: &Checked, p: &Program, entry: &str, budget: Budget) -> (Execution, u64) {
    let mut it = Interp::new(p).expect("builds").with_checked(c);
    let ex = it.execute(entry, Vec::new(), budget);
    (ex, it.operations())
}

/// A one-line account of a run: the value, the failure, the trap (kind, file, span, function) or
/// the error, and the counts.
pub fn account(e: &Execution) -> String {
    let r = match &e.result {
        Ok(Outcome::Value(v)) => format!("value {}", v.show()),
        Ok(Outcome::Failed(v)) => format!("failed {}", v.show()),
        Err(RunError::Trap(t)) => format!("trap {} {:?} {:?} in `{}`", t.kind.code(), t.file, t.span, t.function),
        Err(other) => format!("error {other:?}"),
    };
    format!(
        "{r}; steps {} depth {} cells {}",
        e.counts.steps, e.counts.depth, e.counts.cells
    )
}

/// Both engines on `entry` (no arguments) under `budget`: (tree, ir), or `None` when the program
/// uses a form lowering does not lower yet (a lambda or a core higher-order function).
pub fn both(src: &str, entry: &str, budget: Budget) -> Option<(Execution, Execution)> {
    let c = checked(src);
    let p = match lowered(&c, entry) {
        Ok(p) => p,
        Err(e) if !e.internal => return None,
        Err(e) => panic!("lowering: {e}\n{src}"),
    };
    Some((
        tree(&c, entry, Vec::new(), budget),
        ir(&c, &p, entry, Vec::new(), budget),
    ))
}

/// Whether the runs agree exactly: the value, the failure or trap (kind, file, span, function)
/// and the step, depth and cell counts. The value is compared by its debug form too, which `show`
/// is not: that tells `-0.0` from `0.0`, so a float agrees to the bit (a NaN's payload aside).
pub fn agree(tree: &Execution, ir: &Execution) -> bool {
    account(tree) == account(ir) && format!("{:?}", tree.result) == format!("{:?}", ir.result)
}

// ---- the corpus: the `rt!(name, "rule", source, want)` programs of bench-eval's tests ----

/// One Rust string literal at `s[i..]` (plain or raw), unescaped; and where it ends.
fn string_lit(s: &[char], mut i: usize) -> Option<(String, usize)> {
    while s.get(i).is_some_and(|c| c.is_whitespace()) {
        i += 1;
    }
    let mut out = String::new();
    if s.get(i) == Some(&'r') {
        let mut hashes = 0;
        i += 1;
        while s.get(i) == Some(&'#') {
            hashes += 1;
            i += 1;
        }
        if s.get(i) != Some(&'"') {
            return None;
        }
        i += 1;
        let close: Vec<char> = std::iter::once('"').chain(std::iter::repeat_n('#', hashes)).collect();
        while i < s.len() {
            if s[i..].starts_with(&close) {
                return Some((out, i + close.len()));
            }
            out.push(s[i]);
            i += 1;
        }
        return None;
    }
    if s.get(i) != Some(&'"') {
        return None;
    }
    i += 1;
    while i < s.len() {
        match s[i] {
            '"' => return Some((out, i + 1)),
            '\\' => {
                i += 1;
                match s.get(i)? {
                    'n' => out.push('\n'),
                    't' => out.push('\t'),
                    '"' => out.push('"'),
                    '\'' => out.push('\''),
                    '\\' => out.push('\\'),
                    'r' => out.push('\r'),
                    '0' => out.push('\0'),
                    'u' => {
                        // \u{XXXX}
                        let close = s[i..].iter().position(|c| *c == '}')?;
                        let hex: String = s[i + 2..i + close].iter().collect();
                        out.push(char::from_u32(u32::from_str_radix(&hex, 16).ok()?)?);
                        i += close;
                    }
                    '\n' => {
                        while s.get(i + 1).is_some_and(|c| c.is_whitespace()) {
                            i += 1;
                        }
                    }
                    _ => return None,
                }
                i += 1;
            }
            c => {
                out.push(c);
                i += 1;
            }
        }
    }
    None
}

/// Every `rt!(name, "id", "source", "want")` in `text`: (name, source).
pub fn rt_programs(text: &str) -> Vec<(String, String)> {
    let s: Vec<char> = text.chars().collect();
    let pat: Vec<char> = "rt!(".chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i + pat.len() < s.len() {
        if s[i..].starts_with(&pat) && (i == 0 || !s[i - 1].is_alphanumeric()) {
            let mut j = i + pat.len();
            while s[j].is_whitespace() {
                j += 1;
            }
            let start = j;
            while s[j].is_alphanumeric() || s[j] == '_' {
                j += 1;
            }
            let name: String = s[start..j].iter().collect();
            if !name.is_empty()
                && s[j] == ','
                && let Some((_id, k)) = string_lit(&s, j + 1)
                && s.get(k) == Some(&',')
                && let Some((src, _)) = string_lit(&s, k + 1)
            {
                out.push((name, src));
            }
            i = j;
        }
        i += 1;
    }
    out
}

/// Every string literal in `text` that reads as a Bench program (it starts, after blanks and an
/// optional `bench 1` line, with a declaration keyword): (line, source without the `bench` line).
/// A small Rust tokenizer: comments and char literals are skipped so a quote in one does not
/// start a string.
pub fn program_literals(text: &str) -> Vec<(usize, String)> {
    const HEADS: [&str; 7] = ["fn ", "type ", "enum ", "union ", "const ", "use ", "///"];
    let s: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let (mut i, mut line) = (0, 1);
    while i < s.len() {
        let c = s[i];
        if c == '\n' {
            line += 1;
            i += 1;
        } else if c == '/' && s.get(i + 1) == Some(&'/') {
            while i < s.len() && s[i] != '\n' {
                i += 1;
            }
        } else if c == '\'' {
            // A char literal ('x', '\n', '\'', '\u{..}'), or a lifetime ('a, '_), which is skipped.
            match s.get(i + 1) {
                Some('\\') => {
                    i += 2;
                    while i < s.len() && s[i] != '\'' {
                        i += 1;
                    }
                    i += 1;
                }
                Some(_) if s.get(i + 2) == Some(&'\'') => i += 3,
                _ => i += 1,
            }
        } else if (c == '"' || (c == 'r' && matches!(s.get(i + 1), Some('"' | '#'))))
            && (i == 0 || !(s[i - 1].is_alphanumeric() || s[i - 1] == '_'))
        {
            let Some((lit, end)) = string_lit(&s, i) else {
                i += 1;
                continue;
            };
            let start_line = line;
            line += s[i..end].iter().filter(|c| **c == '\n').count();
            i = end;
            let body = lit.trim_start();
            let body = body.strip_prefix("bench 1\n").unwrap_or(body);
            if HEADS.iter().any(|h| body.starts_with(h)) {
                out.push((start_line, body.to_string()));
            }
        } else {
            i += 1;
        }
    }
    out
}

/// One program of bench-eval's tests, and the budget it runs under.
pub struct Case {
    pub name: String,
    pub src: String,
    pub budget: Budget,
}

/// The budget of a program found as a bare literal: most are budget probes (an endless loop, a
/// list that grows until the cells run out) that bench-eval runs under a small budget of its own,
/// and at the default budget a debug build spends seconds on each.
pub const LITERAL_BUDGET: Budget = Budget {
    steps: 100_000,
    depth: 372,
    cells: 100_000,
};

/// The cell budget of the `rt!` cases here. The ones that need more than this are the ones that
/// double a string until the cells run out; at the default 10M one of them (join, then replace)
/// takes most of a second per run, and each harness runs it many times over. They trap `cells` at
/// the same site either way; every other case allocates far less.
const RT_CELLS: u64 = 1_000_000;

/// The programs of bench-eval's tests: every `rt!` case by its name, under the default budget
/// but for its cells (`RT_CELLS`), then every other string literal of `tests/*.rs` that reads as a program
/// (`budgets.rs` and the like, which call `show_with` under a budget), named `<file>::L<line>`,
/// under `LITERAL_BUDGET`. A literal another case already holds is left out. Whether each
/// checks, has a `main` and lowers is the caller's to test.
pub fn corpus() -> Vec<Case> {
    let mut all: Vec<Case> = rt_corpus()
        .into_iter()
        .map(|(name, src)| Case {
            name,
            src,
            budget: Budget {
                cells: RT_CELLS,
                ..Budget::default()
            },
        })
        .collect();
    let mut seen: std::collections::HashSet<String> = all.iter().map(|c| c.src.clone()).collect();
    for (stem, text) in eval_test_files() {
        for (line, src) in program_literals(&text) {
            if seen.insert(src.clone()) {
                all.push(Case {
                    name: format!("{stem}::L{line}"),
                    src,
                    budget: LITERAL_BUDGET,
                });
            }
        }
    }
    all
}

fn eval_test_files() -> Vec<(String, String)> {
    // The merged binary's modules, and the few tests that keep their own binary.
    let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("../bench-eval/tests");
    let mut files: Vec<_> = ["it", "."]
        .iter()
        .flat_map(|d| std::fs::read_dir(tests.join(d)).expect("dir"))
        .map(|e| e.expect("entry").path())
        .filter(|p| p.extension().is_some_and(|x| x == "rs"))
        .collect();
    files.sort();
    files
        .into_iter()
        .map(|f| {
            let stem = f.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_string();
            (stem, std::fs::read_to_string(&f).expect("read"))
        })
        .collect()
}

/// The `rt!` cases of bench-eval's tests, by name.
pub fn rt_corpus() -> Vec<(String, String)> {
    let mut all = Vec::new();
    for (stem, text) in eval_test_files() {
        for (name, src) in rt_programs(&text) {
            all.push((format!("{stem}::{name}"), src));
        }
    }
    all
}
