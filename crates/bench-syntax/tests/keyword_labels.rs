//! R4mVUm: a keyword is accepted as a label in a record literal, wherever a field name is allowed
//! (`[lines.keyword-fields]`), as `else` and `in` already were in a call.

use bench_syntax::ast::*;
use bench_syntax::format::format;
use bench_syntax::parse;

/// Every argument label in a function body `return <body>`, in source order, after checking that
/// the text parses and formats to text that parses.
fn labels(body: &str) -> Vec<String> {
    let src = format!("bench 1\nrecord R {{ type: int, fn: int }}\nfn f() -> R {{\n    return {body}\n}}\n");
    let p = parse(&src);
    assert!(p.ok(), "{body}: {:?}", p.diagnostics);
    let again = format(&src).unwrap_or_else(|e| panic!("{body}: did not format: {e:?}"));
    assert!(parse(&again).ok(), "formatted text does not parse:\n{again}");
    assert!(again.contains(body), "formatting changed the literal:\n{again}");
    let mut out = Vec::new();
    for e in &p.ast.exprs {
        let args: &[Arg] = match &e.kind {
            ExprKind::Call { args, .. } | ExprKind::AnonRecord(args) => args,
            ExprKind::Dot { args: Some(args), .. } => args,
            _ => continue,
        };
        out.extend(args.iter().filter_map(|a| a.label.clone()));
    }
    out
}

#[test]
fn a_keyword_labels_an_anonymous_record_literal_field() {
    assert_eq!(labels(".(type: 1, fn: 2)"), ["type", "fn"]);
}

#[test]
fn a_keyword_labels_a_case_literal_field_and_a_call_argument() {
    assert_eq!(labels(".Case(type: 1)"), ["type"]);
    assert_eq!(labels("g(type: 1, fn: 2)"), ["type", "fn"]);
}

#[test]
fn a_keyword_that_starts_an_expression_is_still_not_a_label() {
    for src in [
        "bench 1\nfn f() -> int { return g(none) }\n",
        "bench 1\nfn f() -> int { return g(true, 1) }\n",
    ] {
        assert!(parse(src).ok(), "{src}");
    }
    assert!(!parse("bench 1\nfn f() -> int { return g(type) }\n").ok());
}
