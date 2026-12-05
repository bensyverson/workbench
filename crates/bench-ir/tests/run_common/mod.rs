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

/// Whether the runs agree: equal accounts, except that an `index` or `cells` trap of a store
/// through a place may carry the whole assignment's span in the IR where bench-eval has the
/// place's own (a `Place` holds no span of its own; a finding for the parity leaf). `Some(true)`
/// is that widening.
pub fn agree(src: &str, tree: &Execution, ir: &Execution) -> Option<bool> {
    let (a, b) = (account(tree), account(ir));
    if a == b {
        return Some(false);
    }
    if let (Err(RunError::Trap(x)), Err(RunError::Trap(y))) = (&tree.result, &ir.result)
        && matches!(x.kind, bench_rt::TrapKind::Index | bench_rt::TrapKind::Cells)
        && x.kind == y.kind
        && x.file == y.file
        && x.function == y.function
        && y.span.start <= x.span.start
        && x.span.end <= y.span.end
        && tree.counts == ir.counts
        && store_through_a_place(src, y.span)
    {
        return Some(true);
    }
    None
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

/// The programs of every `tests/*.rs` file of bench-eval that holds `rt!` cases.
pub fn corpus() -> Vec<(String, String)> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../bench-eval/tests");
    let mut files: Vec<_> = std::fs::read_dir(dir)
        .expect("dir")
        .map(|e| e.expect("entry").path())
        .filter(|p| p.extension().is_some_and(|x| x == "rs"))
        .collect();
    files.sort();
    let mut all = Vec::new();
    for f in files {
        let stem = f.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_string();
        let text = std::fs::read_to_string(&f).expect("read");
        for (name, src) in rt_programs(&text) {
            all.push((format!("{stem}::{name}"), src));
        }
    }
    all
}

/// Whether the source at `span` is a store through a place or a changing call (an assignment, or
/// a call of `push`, `insert`, `remove`, `swapAt`, `truncate`, `removeFirst`, `removeLast`, or a call
/// that passes a place `&<place>` to an `inout` parameter): the
/// only nodes whose place the IR does not give a span of its own.
pub fn store_through_a_place(src: &str, span: wb_base::Span) -> bool {
    let text = src.get(span.start..span.end).unwrap_or("");
    let plain = text
        .replace("==", "")
        .replace("!=", "")
        .replace("<=", "")
        .replace(">=", "")
        .replace("=>", "");
    plain.contains('=')
        || text.contains('&')
        || [
            "push(",
            "insert(",
            "remove(",
            "swapAt(",
            "truncate(",
            "removeFirst(",
            "removeLast(",
        ]
        .iter()
        .any(|c| text.contains(c))
}
