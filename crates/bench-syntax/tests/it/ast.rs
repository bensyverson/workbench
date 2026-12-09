//! The typed tree and the diagnostics, by hand-written cases (the goldens cover the JS parity).

use bench_syntax::ast::*;
use bench_syntax::codes::{CODES, registry};
use bench_syntax::{Parsed, parse};
use wb_base::{OffsetMap, Span};

fn parsed_ok(src: &str) -> Parsed {
    let p = parse(src);
    assert!(p.ok(), "{src:?}: {:?}", p.diagnostics);
    p
}

fn codes_of(src: &str) -> Vec<String> {
    parse(src).diagnostics.iter().map(|d| d.code.clone()).collect()
}

fn fn_body(p: &Parsed, decl: usize) -> &Block {
    let Decl::Fn(f) = &p.file.decls[decl] else {
        panic!("not a fn")
    };
    &p.ast[f.body]
}

#[test]
fn a_function_is_a_typed_tree_with_byte_spans() {
    let src = "bench 1\nfn f(x: int) -> int {\n  return x + 1 * 2\n}\n";
    let p = parsed_ok(src);
    assert_eq!(p.file.edition, Some(1.0));
    let Decl::Fn(f) = &p.file.decls[0] else {
        panic!("not a fn")
    };
    assert_eq!(f.head.name, "f");
    assert!(!f.head.public);
    assert_eq!(
        &src[f.head.span.start..f.head.span.end],
        "fn f(x: int) -> int {\n  return x + 1 * 2\n}"
    );
    assert_eq!(f.params[0].name, "x");
    let TypeKind::Named { name, qualifier } = &p.ast[f.params[0].param_type].kind else {
        panic!()
    };
    assert_eq!((name.as_str(), qualifier.as_ref()), ("int", None));
    let block = fn_body(&p, 0);
    let StmtKind::Return(Some(e)) = &p.ast[block.stmts[0]].kind else {
        panic!("not a return")
    };
    let ExprKind::Binary {
        op: BinaryOp::Add,
        left,
        right,
    } = &p.ast[*e].kind
    else {
        panic!("not an add")
    };
    assert!(matches!(p.ast[*left].kind, ExprKind::Ident(ref n) if n == "x"));
    let ExprKind::Binary { op: BinaryOp::Mul, .. } = &p.ast[*right].kind else {
        panic!("1 * 2 binds tighter")
    };
    assert_eq!(&src[p.ast[*e].span.start..p.ast[*e].span.end], "x + 1 * 2");
}

#[test]
fn spans_are_utf8_bytes_and_the_offset_map_gives_utf16() {
    let src = "bench 1\nlet S: String = \"é😀\"\nlet T: int = 1 +\n";
    let p = parse(src);
    let Decl::Const { value, .. } = &p.file.decls[0] else {
        panic!("not a const")
    };
    let span = p.ast[*value].span;
    assert_eq!(&src[span.start..span.end], "\"é😀\"");
    assert_eq!(span.len(), 8, "quote, 2 bytes, 4 bytes, quote");
    let map = OffsetMap::new(src);
    assert_eq!(
        map.range16(span).map(|[a, b]| b - a),
        Some(5),
        "UTF-16: quote, é, a surrogate pair, quote"
    );
    // The last line's error is past the multibyte text; its range still lands on the right bytes.
    let d = p.diagnostics.last().expect("a diagnostic");
    assert_eq!(d.code, "E001");
    assert_eq!(d.range, Span::new(src.len(), src.len()));
}

#[test]
fn a_string_holds_text_and_interpolations() {
    let p = parsed_ok("bench 1\nlet S: String = \"a{x:,.2}b\\n\"\n");
    let Decl::Const { value, .. } = &p.file.decls[0] else {
        panic!()
    };
    let ExprKind::String(parts) = &p.ast[*value].kind else {
        panic!("not a string")
    };
    assert_eq!(parts.len(), 3);
    assert!(matches!(&parts[0], StringPart::Text { value, .. } if value == "a"));
    let StringPart::Interp { expr, format, span } = &parts[1] else {
        panic!("not an interpolation")
    };
    assert_eq!(format.as_deref(), Some(",.2"));
    assert!(matches!(p.ast[*expr].kind, ExprKind::Ident(ref n) if n == "x"));
    assert_eq!(span.len(), "{x:,.2}".len());
    assert!(matches!(&parts[2], StringPart::Text { value, .. } if value == "b\n"));
}

#[test]
fn parentheses_stay_in_the_tree_and_a_leading_minus_folds_into_a_number() {
    let p = parsed_ok("bench 1\nfn f() {\n  let a = (1)\n  let b = -2\n  let c = -x\n}\n");
    let block = fn_body(&p, 0);
    let value = |i: usize| match &p.ast[block.stmts[i]].kind {
        StmtKind::Let { value: Some(v), .. } => &p.ast[*v].kind,
        _ => panic!("not a let"),
    };
    assert!(matches!(value(0), ExprKind::Paren(_)));
    assert!(matches!(value(1), ExprKind::Int { value, raw } if *value == -2.0 && raw == "-2"));
    assert!(matches!(value(2), ExprKind::Unary { op: UnaryOp::Neg, .. }));
}

#[test]
fn declarations_carry_pub_and_doc_comments() {
    let p = parsed_ok("bench 1\n/// One line.\n/// Two lines.\npub record P { x: int, y: int = 0 }\nenum E { a, b }\n");
    let Decl::Record { head, fields, .. } = &p.file.decls[0] else {
        panic!()
    };
    assert!(head.public);
    assert_eq!(head.doc.as_deref(), Some("One line.\nTwo lines."));
    assert_eq!(fields.len(), 2);
    assert!(fields[0].default.is_none() && fields[1].default.is_some());
    let Decl::Enum { head, members } = &p.file.decls[1] else {
        panic!()
    };
    assert_eq!((head.name.as_str(), head.doc.as_ref(), members.len()), ("E", None, 2));
}

#[test]
fn a_broken_function_keeps_what_parsed() {
    let p = parse("bench 1\nfn f() {\n  let a = 1\n  let b = )\n  let c = 3\n}\n");
    assert_eq!(codes_of("bench 1\nfn f() {\n  let b = )\n}\n"), ["E001"]);
    let block = fn_body(&p, 0);
    assert_eq!(
        block.stmts.len(),
        2,
        "the good statements before and after the bad one stay"
    );
}

#[test]
fn every_code_is_registered_in_order_and_is_an_error() {
    let r = registry();
    let codes: Vec<&str> = r.iter().map(|c| c.code).collect();
    let want: Vec<String> = (1..=21).map(|n| format!("E{n:03}")).collect();
    assert_eq!(codes, want.iter().map(String::as_str).collect::<Vec<_>>());
    assert_eq!(CODES.len(), 21);
    assert!(
        CODES
            .iter()
            .all(|c| c.severity == wb_base::Severity::Error && !c.title.is_empty())
    );
}

/// One source for each code, taken from the retired JS parser module's own tests of that code.
const CASES: [(&str, &str); 21] = [
    ("E001", "bench 1\nfn f( {\n}\n"),
    ("E002", "bench 1\nlet S: String = \"abc\n"),
    ("E003", "bench 1\nlet S: String = \"\\q\"\n"),
    ("E004", "bench 1\nlet N: int = 1_000\n"),
    ("E005", "fn f() {\n}\n"),
    ("E006", "bench 1\nfn f() {\n  let a = 1...2\n}\n"),
    ("E007", "bench 1\nfn f() {\n  throw x\n}\n"),
    ("E008", "bench 1\nfn f() {\n  let a = 1\n  + 2\n}\n"),
    ("E009", "bench 1\nfn f() {\n  let a = 1 < 2 < 3\n}\n"),
    ("E010", "bench 1\nfn f() {\n  let a = x ?? 1 + 2\n}\n"),
    ("E011", "bench 1\nfn f() {\n  let a = -x ** 2\n}\n"),
    ("E012", "bench 1\nlet S: String = \"{x:q}\"\n"),
    ("E013", "bench 1\nfn f() {\n  let a = 1;\n}\n"),
    ("E014", "bench 1\nfn f() {\n  for i in 0 .. 3 {\n  }\n}\n"),
    ("E015", "bench 1\nfn f() {\n  match x {\n    foo => 1\n  }\n}\n"),
    ("E016", "bench 1\nfn f() {\n}\nuse \"a.bench\"\n"),
    ("E017", "bench 1\n/* no */\n"),
    ("E018", "bench 1\nfn f() {\n  if a {\n  }\n  else {\n  }\n}\n"),
    ("E019", "bench 1\nfn f() {\n  let a = 0 ..< 3\n}\n"),
    ("E020", "bench 1\nvar x = 1\n"),
    ("E021", ""),
];

#[test]
fn each_code_is_reported_by_a_source_that_earns_it() {
    let deep = format!(
        "bench 1\nfn f() {{\n  let a = {}1{}\n}}\n",
        "(".repeat(200),
        ")".repeat(200)
    );
    for (code, src) in CASES {
        let src = if code == "E021" { deep.as_str() } else { src };
        assert!(
            codes_of(src).iter().any(|c| c == code),
            "{code} is not among {:?} for {src:?}",
            codes_of(src)
        );
    }
}

#[test]
fn the_semicolon_diagnostic_carries_its_fix() {
    let p = parse("bench 1\nfn f() {\n  let a = 1;\n}\n");
    let d = &p.diagnostics[0];
    assert_eq!(d.code, "E013");
    assert_eq!(d.edits.len(), 1);
    assert_eq!(d.edits[0].text, "");
    assert_eq!(d.edits[0].range, d.range);
    let missing = parse("fn f() {\n}\n");
    assert_eq!(missing.diagnostics[0].edits[0].text, "bench 1\n");
}

#[test]
fn a_character_outside_ascii_is_one_diagnostic_naming_the_character() {
    // The JS lexer reports an astral character as two lone surrogates; a Rust string holds one character.
    let p = parse("bench 1\nfn f() {\n  let a = 😀\n}\n");
    let bad: Vec<_> = p.diagnostics.iter().filter(|d| d.code == "E003").collect();
    assert_eq!(bad.len(), 1);
    assert_eq!(bad[0].message, "Unexpected character \"😀\".");
    assert_eq!(bad[0].range.len(), 4);
    let p = parse("bench 1\nfn f() {\n  let a = é\n}\n");
    let bad: Vec<_> = p.diagnostics.iter().filter(|d| d.code == "E003").collect();
    assert_eq!(bad[0].message, "Unexpected character \"é\".");
}

#[test]
fn deep_nesting_is_a_diagnostic_not_a_crash() {
    for n in [150, 151, 400, 3000] {
        let src = format!("bench 1\nlet X: int = {}1{}\n", "(".repeat(n), ")".repeat(n));
        let p = parse(&src);
        assert!(p.diagnostics.iter().any(|d| d.code == "E021") || n < 150, "n = {n}");
    }
    let lists = format!("bench 1\nlet X: int = {}1{}\n", "[".repeat(5000), "]".repeat(5000));
    assert!(parse(&lists).diagnostics.iter().any(|d| d.code == "E021"));
}

/// A wasm host's default stack is 1 MiB; the depth caps must stop every shape of nesting before that.
#[test]
fn pathological_nesting_fits_a_one_megabyte_stack() {
    let n = 5000;
    let shapes: Vec<String> = vec![
        format!("bench 1\nlet X: int = {}1{}\n", "(".repeat(n), ")".repeat(n)),
        format!("bench 1\nlet X: int = {}1{}\n", "[".repeat(n), "]".repeat(n)),
        format!("bench 1\nlet X: int = {}1\n", "(a) => ".repeat(n)),
        format!("bench 1\nlet X: int = {}1\n", "-".repeat(n)),
        format!("bench 1\nlet X: int = {}1\n", "try ".repeat(n)),
        format!("bench 1\nlet X: int = 1{}\n", " ** 1".repeat(n)),
        format!(
            "bench 1\nlet X: int = {}1{}\n",
            "if a { ".repeat(n),
            " } else { 2 }".repeat(n)
        ),
        format!("bench 1\nlet X: {}int{}\n", "[".repeat(n), "]".repeat(n)),
        format!("bench 1\nlet X: {}int{}\n", "(int, ".repeat(n), ")".repeat(n)),
        format!("bench 1\nlet X: {}int{}\n", "Set<".repeat(n), ">".repeat(n)),
        format!("bench 1\nfn f() {{\n{}{}\n}}\n", "if a {\n".repeat(n), "}\n".repeat(n)),
        format!(
            "bench 1\nfn f() {{\n{}{}\n}}\n",
            "while a {\n".repeat(n),
            "}\n".repeat(n)
        ),
        format!(
            "bench 1\nfn f() {{\n{}{}\n}}\n",
            "match a {\n.b => {\n".repeat(n),
            "}\n}\n".repeat(n)
        ),
        format!("bench 1\nlet X: String = \"{}\"\n", "{".repeat(n)),
        format!("bench 1\nlet X: String = {}\n", "\"{".repeat(n * 20)),
        format!("bench 1\nlet X: String = {}1{}\n", "\"{".repeat(n), "}\"".repeat(n)),
        format!("bench 1\nlet X: String = {}1{}\n", "\"{[".repeat(n), "]}\"".repeat(n)),
        "(".repeat(100_000),
        "\"{'\\".repeat(30_000),
    ];
    std::thread::Builder::new()
        .stack_size(1 << 20)
        .spawn(move || {
            for s in &shapes {
                let p = parse(s);
                assert!(!p.ok(), "{:?}", &s[..s.len().min(40)]);
            }
        })
        .expect("spawn")
        .join()
        .expect("parse overflowed 1 MiB or panicked");
}

#[test]
fn diagnostics_are_sorted_by_start() {
    let p = parse("bench 1\nlet a: int = 1_0\n/* x */\nfn f() {\n  let b = 1;\n}\nlet c = \"\\q\"\n");
    assert!(p.diagnostics.len() >= 4);
    assert!(p.diagnostics.windows(2).all(|w| w[0].range.start <= w[1].range.start));
}
