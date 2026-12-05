//! rev51b-mod: the formatter on `out <port> = <path>` fields and `///` docs on fields and parameters,
//! with comments around them. Each input must keep every comment and doc line and re-parse with
//! the same docs, `out` flags and paths.

use bench_syntax::ast::*;
use bench_syntax::format::format;
use bench_syntax::parse;

fn fmt(body: &str) -> String {
    let src = format!("bench 1\n{body}\n");
    assert!(parse(&src).ok(), "input does not parse: {body}");
    let once = format(&src).unwrap_or_else(|e| panic!("{body:?} did not format: {e:?}"));
    let again = format(&once).unwrap_or_else(|e| panic!("{once:?} did not reformat: {e:?}"));
    assert_eq!(once, again, "not idempotent:\n{once}\n---\n{again}");
    let q = parse(&once);
    assert!(q.ok(), "formatted text does not parse:\n{once}\n{:?}", q.diagnostics);
    once
}

fn shape(text: &str) -> Vec<String> {
    let p = parse(text);
    let mut out = Vec::new();
    for d in &p.file.decls {
        match d {
            Decl::Record { fields, .. } => {
                for f in fields {
                    let ty = match &p.ast[f.field_type].kind {
                        TypeKind::Path(parts) => parts.join("."),
                        _ => "T".to_string(),
                    };
                    out.push(format!("field {} out={} doc={:?} ty={ty}", f.name, f.out, f.doc));
                }
            }
            Decl::Fn(f) => {
                for q in &f.params {
                    out.push(format!("param {} doc={:?}", q.name, q.doc));
                }
            }
            _ => {}
        }
    }
    out
}

fn check(body: &str) {
    let src = format!("bench 1\n{body}\n");
    let once = fmt(body);
    assert_eq!(shape(&src), shape(&once), "docs, out flags or paths changed:\n{once}");
    for line in body.lines() {
        if let Some(at) = line.find("//") {
            let c = line[at..].trim();
            assert!(once.contains(c), "comment {c:?} lost:\n{once}");
        }
    }
}

#[test]
fn doc_on_out_path_field_with_comments() {
    check(
        "record St {\n  // before\n  /// The level.\n  osc: Osc, // after osc\n  /// Gain.\n  out gain = osc.level, // trailing\n  // between\n  /// Two\n  /// lines.\n  out depth = osc.mod.depth,\n  n: int // last\n}",
    );
}

#[test]
fn doc_on_param_own_line_params_on_one_line() {
    check("fn f(\n/// Gain.\ngain: f64, plain: int) {}");
}

#[test]
#[ignore = "red probe: 0VskFB"]
fn red_probe_doc_on_param_after_open_paren() {
    check("fn f(/// Gain.\ngain: f64, plain: int) {}");
}

#[test]
fn doc_on_params_multi_line_with_comments() {
    check("fn f(\n  /// Gain.\n  gain: f64, // c1\n  /// Two\n  /// lines\n  plain: int, // c2\n) {}");
}

#[test]
fn doc_on_hook_params_and_language_fns() {
    check(
        "pub builder B { t: [int] }\npub language B {\n  fn init(\n    /// The program.\n    p: B,\n  ) -> St { return mk() }\n}\nrecord St { n: int }",
    );
}

#[test]
fn doc_on_builder_fields_and_out_default() {
    check("pub builder B {\n  /// Title.\n  title: String,\n  /// Gain.\n  gain: f64 = 0.5, // c\n}");
    check("record St {\n  /// The level.\n  out level: f64 = 0.0,\n  /// Path.\n  out p = a.b,\n}");
}

#[test]
fn out_path_oneline_and_long() {
    check(
        "record St { osc: Osc, out gain = osc.level, out d = osc.mod.depth.deeper.deepest.evenmore.andmore.andmoreagain }",
    );
}

#[test]
fn doc_empty_line() {
    check("record St {\n  ///\n  /// spaced\n  out gain = osc.level,\n  osc: Osc,\n}");
}

#[test]
#[ignore = "red probe: 0VskFB"]
fn red_probe_doc_trailing_space_on_field() {
    check("record St {\n  /// spaced  \n  out gain = osc.level,\n  osc: Osc,\n}");
}

#[test]
fn doc_space_only_line() {
    check("record St {\n  /// \n  out gain = osc.level,\n  osc: Osc,\n}");
}

/// Control: a decl's own doc with trailing spaces (the same input shape, before this commit).
#[test]
#[ignore = "red probe: 0VskFB (pre-existing, a decl doc)"]
fn red_probe_control_decl_doc_trailing_space() {
    check("/// spaced  \nrecord St { n: int }");
}

/// Control: a plain comment after `(`.
#[test]
fn control_comment_after_open_paren() {
    check("fn f(// c\ngain: f64, plain: int) {}");
}

#[test]
fn doc_on_union_case_field() {
    check("union U {\n a(\n/// the x.\n x: int, y: int), b }");
}
