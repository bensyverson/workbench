//! Reviewer probes (review-syntax46): operator precedence and layout rules checked against
//! kit/bench/LANGUAGE.md ([decide.precedence], [lines.statements], [settle.lex-*]), not the JS parser.

use bench_syntax::ast::*;
use bench_syntax::{Parsed, parse};

fn show(p: &Parsed, id: ExprId) -> String {
    match &p.ast[id].kind {
        ExprKind::Ident(n) => n.clone(),
        ExprKind::Int { raw, .. } => raw.clone(),
        ExprKind::Paren(e) => format!("({})", show(p, *e)),
        ExprKind::Unary { op, operand } => format!("({}{})", op.as_str(), show(p, *operand)),
        ExprKind::Try(e) => format!("(try {})", show(p, *e)),
        ExprKind::Binary { op, left, right } => format!("({} {} {})", show(p, *left), op.as_str(), show(p, *right)),
        ExprKind::Is { operand, .. } => format!("(is {})", show(p, *operand)),
        ExprKind::Member { object, name, .. } => format!("{}.{name}", show(p, *object)),
        ExprKind::Call { callee, args } => {
            format!(
                "{}({})",
                show(p, *callee),
                args.iter().map(|a| show(p, a.value)).collect::<Vec<_>>().join(",")
            )
        }
        other => format!("{other:?}"),
    }
}

/// The one `let v = <expr>` in a function body, shown fully parenthesized.
fn tree(expr: &str) -> String {
    let p = parse(&format!("bench 1\nfn f() {{\n  let v = {expr}\n}}\n"));
    assert!(p.ok(), "{expr}: {:?}", p.diagnostics);
    let Decl::Fn(f) = &p.file.decls[0] else { panic!() };
    let StmtKind::Let { value: Some(e), .. } = &p.ast[p.ast[f.body].stmts[0]].kind else {
        panic!()
    };
    show(&p, *e)
}

#[test]
fn binary_operators_bind_as_the_precedence_table_says() {
    assert_eq!(tree("a << b * c"), "((a << b) * c)");
    assert_eq!(tree("a * b << c"), "(a * (b << c))");
    assert_eq!(tree("a & b + c"), "((a & b) + c)");
    assert_eq!(tree("a + b & c"), "(a + (b & c))");
    assert_eq!(tree("a | b ^ c + d"), "(((a | b) ^ c) + d)");
    assert_eq!(tree("a *% b +% c"), "((a *% b) +% c)");
    assert_eq!(tree("a +| b -| c"), "((a +| b) -| c)");
    assert_eq!(tree("a - b - c"), "((a - b) - c)");
    assert_eq!(tree("a / b % c"), "((a / b) % c)");
    assert_eq!(tree("a ?? b ?? c"), "(a ?? (b ?? c))");
    assert_eq!(tree("a + b < c + d"), "((a + b) < (c + d))");
    assert_eq!(tree("a < b && c < d || e"), "(((a < b) && (c < d)) || e)");
    assert_eq!(tree("a || b && c"), "(a || (b && c))");
    assert_eq!(tree("a == b && c != d"), "((a == b) && (c != d))");
    assert_eq!(tree("a ** b ** c"), "(a ** (b ** c))");
    assert_eq!(tree("a * b ** c"), "(a * (b ** c))");
    assert_eq!(tree("2 ** -1"), "(2 ** -1)");
    assert_eq!(tree("-a * b"), "((-a) * b)");
    assert_eq!(tree("!a && b"), "((!a) && b)");
    assert_eq!(tree("~a + b"), "((~a) + b)");
    assert_eq!(tree("-a.b"), "(-a.b)");
    assert_eq!(tree("-2.abs()"), "(-2.abs())");
    assert_eq!(tree("try f(x) + 1"), "((try f(x)) + 1)");
    assert_eq!(tree("a ?? (b + c)"), "(a ?? ((b + c)))");
    assert_eq!(tree("x - 1"), "(x - 1)");
    assert_eq!(tree("x -1"), "(x - 1)");
}

fn codes(src: &str) -> Vec<String> {
    parse(src).diagnostics.iter().map(|d| d.code.clone()).collect()
}

fn in_fn(body: &str) -> String {
    format!("bench 1\nfn f() {{\n{body}\n}}\n")
}

#[test]
fn refusals_the_spec_names() {
    assert_eq!(codes(&in_fn("let v = a < b < c")), ["E009"]);
    assert_eq!(codes(&in_fn("let v = a == b != c")), ["E009"]);
    assert_eq!(codes(&in_fn("let v = a is _ == c")), ["E009"]);
    assert_eq!(codes(&in_fn("let v = a < b == c")), ["E009"]);
    assert_eq!(codes(&in_fn("let v = (a < b) < c")), Vec::<String>::new());
    assert_eq!(codes(&in_fn("let v = a ?? b + c")), ["E010"]);
    assert_eq!(codes(&in_fn("let v = a + b ?? c")), ["E010"]);
    assert_eq!(codes(&in_fn("let v = -x ** 2")), ["E011"]);
    assert_eq!(codes(&in_fn("let v = -2 ** 2")), ["E011"]);
    assert_eq!(codes(&in_fn("let v = a ..< b")), ["E019"]);
    assert_eq!(codes(&in_fn("let v = a\n&& b")), ["E008"]);
    assert_eq!(codes(&in_fn("let v = a\n+ b")), ["E008"]);
    assert_eq!(codes(&in_fn("let v = a &&\nb")), Vec::<String>::new());
    assert_eq!(codes(&in_fn("let v = a\n.b\n.c")), Vec::<String>::new());
    assert_eq!(codes(&in_fn("let v = f(a,\nb\n)")), Vec::<String>::new());
    assert_eq!(codes(&in_fn("if a {\n}\nelse {\n}")), ["E018"]);
    assert_eq!(codes(&in_fn("return\n1")), Vec::<String>::new());
}

#[test]
fn return_value_on_the_next_line_returns_nothing() {
    let p = parse(&in_fn("return\n1"));
    let Decl::Fn(f) = &p.file.decls[0] else { panic!() };
    let b = &p.ast[f.body];
    assert!(matches!(p.ast[b.stmts[0]].kind, StmtKind::Return(None)));
    assert_eq!(b.stmts.len(), 2);
}

#[test]
fn a_tuple_index_is_never_a_float() {
    let p = parse(&in_fn("let v = t.0.1"));
    assert!(p.ok(), "{:?}", p.diagnostics);
    assert_eq!(tree("t.0.1"), "t.0.1");
}

#[test]
fn doc_comments_attach_to_the_next_declaration_only() {
    let src = "bench 1\n/// first\nfn a() {\n  /// stray\n}\nfn b() {\n}\n\n/// third\n\nfn c() {\n}\n/// fourth\n/// line\npub fn d() {\n}\nfn e() {} /// trailing\nfn g() {\n}\n";
    let p = parse(src);
    assert!(p.ok(), "{:?}", p.diagnostics);
    let docs: Vec<_> = p.file.decls.iter().map(|d| d.head().doc.clone()).collect();
    assert_eq!(
        docs,
        [
            Some("first".to_string()),
            None,
            None,
            Some("fourth\nline".to_string()),
            None,
            None
        ]
    );
}

#[test]
fn the_string_that_cannot_span_lines_does_not() {
    // A backslash before the newline is an error, and it must not carry the string onto the next line.
    let src = "bench 1\nlet A: String = \"x\\\nlet B: int = 1\n";
    let p = parse(src);
    assert!(!p.ok());
    assert!(
        p.file.decls.len() == 2,
        "the next line's declaration was swallowed: {} decls",
        p.file.decls.len()
    );
}

#[test]
fn a_char_that_cannot_span_lines_does_not() {
    let p = parse("bench 1\nlet A: Char = '\\\nlet B: int = 1\n");
    assert!(!p.ok());
    assert_eq!(p.file.decls.len(), 2);
}

#[test]
fn integer_literal_edges() {
    use bench_syntax::lexer::js_number;
    assert_eq!(js_number("0x10"), 16.0);
    assert_eq!(js_number("0XfF"), 255.0);
    assert!(js_number("0x").is_nan());
    assert!(js_number("1_000").is_nan());
    assert_eq!(js_number("1e3"), 1000.0);
    assert_eq!(js_number("1E-2"), 0.01);
    assert_eq!(js_number("00012"), 12.0);
    assert_eq!(js_number("1e999"), f64::INFINITY);
    assert_eq!(codes(&in_fn("let v = 1_000")), ["E004"]);
    assert_eq!(codes(&in_fn("let v = 0x")), ["E004"]);
    assert_eq!(codes(&in_fn("let v = 1e")), ["E004"]);
    assert_eq!(codes(&in_fn("let v = 0b11")), ["E004"]);
}
