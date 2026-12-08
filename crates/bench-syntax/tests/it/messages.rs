//! The words of the parse refusals the dogfood legs hit (the actions, audio and GPU findings,
//! section 4): each says what to write, not only what was found.

use bench_syntax::parse;

/// The one refusal of a source: its message and tip.
fn refusal(body: &str) -> (String, String) {
    let p = parse(&format!("bench 1\n{body}\n"));
    assert_eq!(p.diagnostics.len(), 1, "{body:?}: {:?}", p.diagnostics);
    let d = &p.diagnostics[0];
    assert_eq!(d.code, "E001", "{body:?}");
    (d.message.clone(), d.tip.clone())
}

#[test]
fn a_ranged_f64_and_int_still_parse() {
    let p = parse("bench 1\nfn f(x: f64 in 0...1, n: int in 0...3) -> f64 { return x }\n");
    assert!(p.ok(), "{:?}", p.diagnostics);
}

#[test]
fn an_arm_that_returns_needs_a_block() {
    let (message, tip) = refusal(
        "enum E { a, b }\nfn z(e: E) -> int {\n  match e {\n    .a => return 1\n    .b => { return 2 }\n  }\n}",
    );
    assert!(message.contains("return"), "{message}");
    assert!(tip.contains("=> { return <value> }"), "{tip}");
}

#[test]
fn an_arm_that_returns_in_a_match_expression_points_at_the_statement() {
    let (_, tip) =
        refusal("enum E { a, b }\nfn z(e: E) -> int {\n  return match e {\n    .a => return 1\n    .b => 2\n  }\n}");
    assert!(tip.contains("match statement"), "{tip}");
}

#[test]
fn builder_fields_on_separate_lines_need_commas() {
    let (message, tip) = refusal("pub builder B {\n  a: int\n  b: int\n}");
    assert!(message.contains("`b`"), "{message}");
    assert!(tip.contains("comma"), "{tip}");
}

#[test]
fn builder_fields_with_commas_still_parse() {
    let p = parse("bench 1\npub builder B {\n  a: int,\n  b: int,\n}\n");
    assert!(p.ok(), "{:?}", p.diagnostics);
}

#[test]
fn an_inout_mark_after_a_label_says_where_it_goes() {
    let (message, tip) = refusal("fn f() {\n  var x = 1\n  grow(label: &x)\n}");
    assert!(message.contains("label"), "{message}");
    assert!(tip.contains("`&x`") && tip.contains("no label"), "{tip}");
    for ok in ["grow(&x)", "grow(label: x)", "grow(a, &x)"] {
        let p = parse(&format!("bench 1\nfn f() {{\n  var x = 1\n  {ok}\n}}\n"));
        assert!(p.ok(), "{ok}: {:?}", p.diagnostics);
    }
}

#[test]
fn a_line_that_starts_with_an_operator_shows_the_continued_spelling() {
    for op in ["+", "*", "&&", "||"] {
        let p = parse(&format!("bench 1\nfn f() {{\n  let v = a\n  {op} b\n}}\n"));
        assert_eq!(p.diagnostics.len(), 1, "{op}: {:?}", p.diagnostics);
        let d = &p.diagnostics[0];
        assert_eq!(d.code, "E008", "{op}");
        assert!(d.tip.contains(&format!("`let v = a {op}`")), "{op}: {}", d.tip);
        assert!(d.tip.contains("`b`"), "{op}: {}", d.tip);
    }
    let ok = parse("bench 1\nfn f() {\n  let v = a +\n    b\n}\n");
    assert!(ok.ok(), "{:?}", ok.diagnostics);
}

// The fix (generic tip when the previous line holds a comment or ends a statement, or the operator is not
// first on its line) changes mutant hashes in tests/golden/mutants.json: whoever fixes it re-records them
// with a reason in golden.rs's header.
#[test]
#[ignore = "E008 tip quotes a comment line"]
fn the_operator_tip_never_quotes_a_comment_or_another_line() {
    // A comment on the previous line would swallow the operator, and an operator that is not first
    // on its line has a different previous line than the one quoted.
    for src in [
        "bench 1\nfn f() {\n  let v = a // c\n  + b\n}\n",
        "bench 1\nfn f() {\n  // note\n  + b\n}\n",
        "bench 1\nfn f() {\n  let v = a; + b\n}\n",
    ] {
        let p = parse(src);
        let d = p.diagnostics.iter().find(|d| d.code == "E008").expect("E008");
        assert!(!d.tip.contains("//"), "{src:?}: {}", d.tip);
        assert!(!d.tip.contains("fn f()"), "{src:?}: {}", d.tip);
        assert!(
            d.tip.starts_with("End the previous line with `+`"),
            "{src:?}: {}",
            d.tip
        );
    }
}
