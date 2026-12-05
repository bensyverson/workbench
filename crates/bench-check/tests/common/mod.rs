//! Helpers shared by the integration tests.
#![allow(dead_code)]

use bench_check::visit::{Visitor, walk_file};
use bench_check::*;
use bench_syntax::ast::{ExprId, PatternId, StmtId};

/// The source of a test program: the edition line, then the body.
pub fn src(body: &str) -> String {
    format!("bench 1\n{body}\n")
}

pub fn run(body: &str) -> Checked {
    check_source(&src(body))
}

pub fn describe(c: &Checked) -> String {
    c.diagnostics
        .iter()
        .map(|d| format!("{} {} ({})", d.diagnostic.code, d.diagnostic.message, d.diagnostic.tip))
        .collect::<Vec<_>>()
        .join("\n")
}

struct Completeness<'a> {
    file: &'a CheckedFile,
    problems: Vec<String>,
}

impl Visitor for Completeness<'_> {
    fn expr(&mut self, id: ExprId) {
        match self.file.expr(id) {
            None => self.problems.push(format!("expr {} has no info", id.index())),
            Some(i) => {
                if i.ty == bench_check::ty::ERROR && !matches!(i.res, Res::Qualifier(_)) {
                    self.problems.push(format!("expr {} has the error type", id.index()));
                }
                if let Res::Call(c) = &i.res
                    && c.args.iter().any(|a| self.file.expr(a.expr).is_none())
                {
                    self.problems
                        .push(format!("a call at expr {} has an unchecked argument", id.index()));
                }
            }
        }
    }
    fn pattern(&mut self, id: PatternId) {
        if self.file.pattern(id).is_none() {
            self.problems.push(format!("pattern {} has no info", id.index()));
        }
    }
    fn stmt(&mut self, _id: StmtId) {}
}

/// Every expression and pattern reachable from the entry file's declarations is typed and none
/// has the error type.
pub fn assert_complete(c: &Checked) {
    let file = c.file(FileId(0));
    let mut v = Completeness {
        file,
        problems: Vec::new(),
    };
    walk_file(&file.parsed, &mut v);
    assert!(
        v.problems.is_empty(),
        "the checked tree is incomplete: {:?}",
        v.problems
    );
}

/// The program checks clean, and its tree is complete.
pub fn accepts(body: &str) -> Checked {
    let c = run(body);
    assert!(
        c.ok(),
        "expected the program to check, got:\n{}\n--- source ---\n{body}",
        describe(&c)
    );
    assert_complete(&c);
    c
}

/// The program is refused with `code` (and the source itself parses: no `E` findings).
pub fn refuses(body: &str, code: &str) -> Checked {
    let c = run(body);
    let codes = c.codes();
    assert!(
        !codes.iter().any(|x| x.starts_with('E')),
        "the test source does not parse:\n{}\n--- source ---\n{body}",
        describe(&c)
    );
    assert!(
        codes.contains(&code),
        "expected {code}, got {:?}\n{}\n--- source ---\n{body}",
        codes,
        describe(&c)
    );
    c
}

/// Like `refuses`, and the message or tip mentions `needle`.
pub fn refuses_with(body: &str, code: &str, needle: &str) -> Checked {
    let c = refuses(body, code);
    let hit = c.diagnostics.iter().any(|d| {
        d.diagnostic.code == code && (d.diagnostic.message.contains(needle) || d.diagnostic.tip.contains(needle))
    });
    assert!(hit, "{code} does not mention `{needle}`:\n{}", describe(&c));
    c
}

/// A passing case for a rule. The rule id is part of the test, so a failure names it.
#[macro_export]
macro_rules! ok {
    ($name:ident, $rule:literal, $body:expr) => {
        #[test]
        fn $name() {
            let _rule: &str = $rule;
            $crate::common::accepts($body);
        }
    };
}

/// A refusing case for a rule: the program is refused with `$code`.
#[macro_export]
macro_rules! bad {
    ($name:ident, $rule:literal, $code:expr, $body:expr) => {
        #[test]
        fn $name() {
            let _rule: &str = $rule;
            $crate::common::refuses($body, $code);
        }
    };
    ($name:ident, $rule:literal, $code:expr, $body:expr, $needle:literal) => {
        #[test]
        fn $name() {
            let _rule: &str = $rule;
            $crate::common::refuses_with($body, $code, $needle);
        }
    };
}

/// The warnings of a checked program, in order.
pub fn warnings(c: &Checked) -> Vec<&wb_base::Diagnostic> {
    c.diagnostics
        .iter()
        .map(|d| &d.diagnostic)
        .filter(|d| d.severity == wb_base::Severity::Warning)
        .collect()
}

/// The program checks and has no finding of any severity, warnings included.
pub fn quiet(body: &str) -> Checked {
    let c = accepts(body);
    assert!(
        c.diagnostics.is_empty(),
        "expected no warning, got:\n{}\n--- source ---\n{body}",
        describe(&c)
    );
    c
}

/// The program checks (no errors) and warns with `code`; the warning's message or tip mentions
/// `needle` when one is given.
pub fn warns(body: &str, code: &str, needle: &str) -> Checked {
    let c = run(body);
    assert!(
        c.ok(),
        "expected only warnings, got:\n{}\n--- source ---\n{body}",
        describe(&c)
    );
    let hit: Vec<_> = warnings(&c).into_iter().filter(|d| d.code == code).collect();
    assert!(
        !hit.is_empty(),
        "expected warning {code}, got:\n{}\n--- source ---\n{body}",
        describe(&c)
    );
    assert!(
        hit.iter().all(|d| !d.tip.is_empty()),
        "a warning carries a tip:\n{}",
        describe(&c)
    );
    assert!(
        needle.is_empty() || hit.iter().any(|d| d.message.contains(needle) || d.tip.contains(needle)),
        "{code} does not mention `{needle}`:\n{}",
        describe(&c)
    );
    c
}

/// A passing case for an advice rule: no finding at all, not even a warning.
#[macro_export]
macro_rules! quiet {
    ($name:ident, $rule:literal, $body:expr) => {
        #[test]
        fn $name() {
            let _rule: &str = $rule;
            $crate::common::quiet($body);
        }
    };
}

/// A warning case for an advice rule: the program checks and warns with `$code`.
#[macro_export]
macro_rules! warns {
    ($name:ident, $rule:literal, $code:expr, $body:expr) => {
        $crate::warns!($name, $rule, $code, $body, "");
    };
    ($name:ident, $rule:literal, $code:expr, $body:expr, $needle:literal) => {
        #[test]
        fn $name() {
            let _rule: &str = $rule;
            $crate::common::warns($body, $code, $needle);
        }
    };
}

/// A multi-file program: `entry` as `main.bench` and the other files by path.
pub fn program(entry: &str, files: &[(&str, &str)]) -> Checked {
    let mut m = MemorySources::new();
    for (p, t) in files {
        m = m.with_file(p, &format!("bench 1\n{t}\n"));
    }
    check("main.bench", &format!("bench 1\n{entry}\n"), &m)
}

pub fn program_accepts(entry: &str, files: &[(&str, &str)]) -> Checked {
    let c = program(entry, files);
    assert!(c.ok(), "expected the program to check, got:\n{}", describe(&c));
    c
}

pub fn program_refuses(entry: &str, files: &[(&str, &str)], code: &str) -> Checked {
    let c = program(entry, files);
    assert!(
        c.codes().contains(&code),
        "expected {code}, got {:?}\n{}",
        c.codes(),
        describe(&c)
    );
    c
}

/// A program with data files: `entry` as `main.bench`, the other `.bench` files by path, and the
/// data files (`[settle.data-checked]`) by their resolved path.
pub fn program_data(entry: &str, files: &[(&str, &str)], data: &[(&str, &str)]) -> Checked {
    let mut m = MemorySources::new();
    for (p, t) in files {
        m = m.with_file(p, &format!("bench 1\n{t}\n"));
    }
    for (p, t) in data {
        m = m.with_data_file(p, t.as_bytes());
    }
    check("main.bench", &format!("bench 1\n{entry}\n"), &m)
}

pub fn data_accepts(entry: &str, files: &[(&str, &str)], data: &[(&str, &str)]) -> Checked {
    let c = program_data(entry, files, data);
    assert!(c.ok(), "expected the program to check, got:\n{}", describe(&c));
    c
}

/// Refused with `code`, and the message or tip mentions `needle`.
pub fn data_refuses(entry: &str, files: &[(&str, &str)], data: &[(&str, &str)], code: &str, needle: &str) -> Checked {
    let c = program_data(entry, files, data);
    let hit = c.diagnostics.iter().any(|d| {
        d.diagnostic.code == code && (d.diagnostic.message.contains(needle) || d.diagnostic.tip.contains(needle))
    });
    assert!(
        hit,
        "expected {code} mentioning `{needle}`, got {:?}\n{}",
        c.codes(),
        describe(&c)
    );
    c
}

/// A passing case for a rule that reads data files.
#[macro_export]
macro_rules! ok_data {
    ($name:ident, $rule:literal, $entry:expr, $files:expr, $data:expr) => {
        #[test]
        fn $name() {
            let _rule: &str = $rule;
            $crate::common::data_accepts($entry, $files, $data);
        }
    };
}

/// A refusing case for a rule that reads data files: `$code`, mentioning `$needle`.
#[macro_export]
macro_rules! bad_data {
    ($name:ident, $rule:literal, $code:expr, $entry:expr, $files:expr, $data:expr, $needle:literal) => {
        #[test]
        fn $name() {
            let _rule: &str = $rule;
            $crate::common::data_refuses($entry, $files, $data, $code, $needle);
        }
    };
}

/// A passing multi-file case for a rule.
#[macro_export]
macro_rules! ok_files {
    ($name:ident, $rule:literal, $entry:expr, $files:expr) => {
        #[test]
        fn $name() {
            let _rule: &str = $rule;
            $crate::common::program_accepts($entry, $files);
        }
    };
}

/// A refusing multi-file case for a rule.
#[macro_export]
macro_rules! bad_files {
    ($name:ident, $rule:literal, $code:expr, $entry:expr, $files:expr) => {
        #[test]
        fn $name() {
            let _rule: &str = $rule;
            $crate::common::program_refuses($entry, $files, $code);
        }
    };
}

/// Applies every edit to `text`, last first so earlier byte offsets stay true. Panics on edits
/// that overlap or lie outside the text.
pub fn apply_edits(text: &str, edits: &[wb_base::Edit]) -> String {
    let mut sorted: Vec<&wb_base::Edit> = edits.iter().collect();
    sorted.sort_by_key(|e| (e.range.start, e.range.end));
    for w in sorted.windows(2) {
        assert!(
            w[0].range.end <= w[1].range.start,
            "edits overlap: {:?} and {:?}",
            w[0],
            w[1]
        );
    }
    let mut out = text.to_string();
    for e in sorted.iter().rev() {
        let (a, b) = (e.range.start, e.range.end);
        assert!(
            b <= out.len() && out.is_char_boundary(a) && out.is_char_boundary(b),
            "edit {e:?} is outside the text"
        );
        out.replace_range(a..b, &e.text);
    }
    out
}

/// The program is refused with `code`; that code's edits are applied to the source and it is
/// checked again. The code must be gone and exactly `remaining` must be left (empty: the
/// program checks). Gives the fixed source, edition line included.
pub fn fixes(body: &str, code: &str, remaining: &[&str]) -> String {
    let source = src(body);
    let c = check_source(&source);
    assert!(
        c.codes().contains(&code),
        "expected {code}, got {:?}\n{}\n--- source ---\n{body}",
        c.codes(),
        describe(&c)
    );
    let edits: Vec<wb_base::Edit> = c
        .diagnostics
        .iter()
        .filter(|d| d.diagnostic.code == code)
        .flat_map(|d| d.diagnostic.edits.clone())
        .collect();
    assert!(!edits.is_empty(), "{code} carries no edit:\n{}", describe(&c));
    let fixed = apply_edits(&source, &edits);
    let again = check_source(&fixed);
    assert!(
        !again.codes().contains(&code),
        "{code} is still there after the edits:\n{}\n--- fixed source ---\n{fixed}",
        describe(&again)
    );
    let mut left: Vec<&str> = again.codes();
    left.sort();
    left.dedup();
    let mut want: Vec<&str> = remaining.to_vec();
    want.sort();
    assert_eq!(
        left,
        want,
        "after the edits:\n{}\n--- fixed source ---\n{fixed}",
        describe(&again)
    );
    fixed
}
