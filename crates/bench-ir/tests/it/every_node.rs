//! The hand-built program that uses every node kind: it verifies, and its printed text is the
//! golden in `tests/golden/every_node.txt`.

use crate::common;
use bench_ir::*;
use common::every::*;
use common::*;
use std::collections::BTreeSet;

/// The variant name of a node's `Debug` form.
fn variant(debug: String) -> String {
    debug.chars().take_while(|c| c.is_alphanumeric()).collect::<String>()
}

#[test]
fn the_program_uses_every_expression_and_statement_kind() {
    let p = every_node();
    let mut exprs = BTreeSet::new();
    let mut stmts = BTreeSet::new();
    for f in &p.funcs {
        for e in &f.exprs {
            exprs.insert(variant(format!("{:?}", e.kind)));
        }
        for s in &f.stmts {
            stmts.insert(variant(format!("{:?}", s.kind)));
        }
    }
    let want_e: BTreeSet<String> = EXPR_KINDS.iter().map(|s| s.to_string()).collect();
    let want_s: BTreeSet<String> = STMT_KINDS.iter().map(|s| s.to_string()).collect();
    assert_eq!(exprs, want_e, "expression kinds");
    assert_eq!(stmts, want_s, "statement kinds");
}

#[test]
fn the_program_uses_every_type_kind() {
    let p = every_node();
    let kinds: BTreeSet<String> = p.types.iter().map(|(_, t)| variant(format!("{t:?}"))).collect();
    for want in [
        "Int", "Float", "Bool", "Char", "Str", "Bytes", "Vec", "List", "Map", "Set", "Tuple", "Opt", "Record", "Enum",
        "Union", "Closures", "Unit",
    ] {
        assert!(kinds.contains(want), "no {want} type; have {kinds:?}");
    }
}

#[test]
fn the_program_verifies() {
    assert_passes(&every_node());
}

#[test]
fn the_printed_text_is_the_golden() {
    let got = print_program(&every_node());
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/every_node.txt");
    if std::env::var("BLESS_GOLDEN").is_ok() {
        std::fs::write(path, &got).expect("write golden");
    }
    let want = std::fs::read_to_string(path).expect("golden file (BLESS_GOLDEN=1 writes it)");
    assert_eq!(got, want, "printed text differs from {path}");
}

#[test]
fn printing_is_deterministic() {
    assert_eq!(print_program(&every_node()), print_program(&every_node()));
}

#[test]
fn expression_spans_are_printed_on_request() {
    let p = every_node();
    let plain = print_program(&p);
    let with = print_program_with(&p, &PrintOptions { expr_spans: true });
    assert!(with.len() > plain.len());
    assert!(with.contains("@0:"));
}

#[test]
fn a_broken_program_prints_without_panicking() {
    // Every bad id the verifier can name, printed.
    let mut c = Ctx::new();
    c.unit_fn(|b, c| {
        let x = b.local("x", TypeId(999));
        let call = b.expr(
            c.i32,
            ExprKind::Call {
                func: FuncId(40),
                args: vec![],
            },
        );
        vec![let_(b, x, call), let_(b, x, ExprId(77)), StmtId(99)]
    });
    c.p.entries.push(("main".into(), FuncId(5)));
    let text = print_program(&c.p);
    assert!(text.contains("t?999"), "{text}");
}
