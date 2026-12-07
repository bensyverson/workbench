//! The words of three parse refusals the dogfood legs hit (the actions, audio and GPU findings,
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
fn a_ranged_f32_says_it_is_drafted_and_not_built() {
    let (message, tip) = refusal("fn f(x: f32) -> f32 {\n  let c: f32 in 0...1 = x\n  return c\n}");
    assert!(message.contains("f32 in"), "{message}");
    assert!(message.contains("drafted"), "{message}");
    assert!(tip.contains("range.type"), "{tip}");
    assert!(tip.contains("f64 in"), "{tip}");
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
