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
