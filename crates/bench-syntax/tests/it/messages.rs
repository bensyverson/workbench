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

#[test]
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

// ---- The photo rerun findings (project/2026-12-11-photo-rerun-findings.md): `and` and `or` ----

#[test]
fn the_logic_words_name_the_logic_operators() {
    for word in ["and", "or"] {
        let p = parse(&format!("bench 1\nfn f() {{\n  let x = 1 {word} 2\n}}\n"));
        assert_eq!(p.diagnostics.len(), 1, "{word}: {:?}", p.diagnostics);
        let d = &p.diagnostics[0];
        assert_eq!(d.code, "E001", "{word}: {}", d.message);
        assert_eq!(
            d.message,
            format!("Unexpected `{word}`; expected the end of the line."),
            "{word}"
        );
        assert_eq!(d.tip, "Bench's logic operators are `&&` and `||`.", "{word}: {}", d.tip);
    }
    let ok = parse("bench 1\nfn f() {\n  let x = true && false\n}\n");
    assert!(ok.ok(), "{:?}", ok.diagnostics);
}

#[test]
fn another_token_at_the_end_of_a_line_keeps_the_new_line_tip() {
    // Only `and` and `or` at this site carry the operators' words; every other unexpected token
    // keeps the tip it had.
    for src in [
        "bench 1\nfn f() {\n  let x = 1 let y = 2\n}\n",
        "bench 1\nfn f() {\n  let x = 1 foo\n}\n",
    ] {
        let p = parse(src);
        assert_eq!(p.diagnostics.len(), 1, "{src:?}: {:?}", p.diagnostics);
        let d = &p.diagnostics[0];
        assert_eq!(d.code, "E001", "{src:?}");
        assert_eq!(
            d.tip, "Start the next statement on a new line; a comma only separates patterns in a match arm.",
            "{src:?}"
        );
    }
}

#[test]
fn a_logic_word_or_a_brace_at_another_site_keeps_its_tip() {
    // `and` inside a call keeps that site's generic tip, and an unexpected `}` keeps its own:
    // the new tip belongs to the end-of-line site alone.
    let p = parse("bench 1\nfn f() {\n  g(1 and 2)\n}\n");
    assert_eq!(p.diagnostics.len(), 1, "{:?}", p.diagnostics);
    assert_eq!(p.diagnostics[0].code, "E001");
    assert_eq!(p.diagnostics[0].message, "Unexpected `and`; expected `)`.");
    assert_eq!(p.diagnostics[0].tip, "Write `)` here.");
    let p = parse("bench 1\nfn f() {\n  let x = }\n}\n");
    let d = p
        .diagnostics
        .iter()
        .find(|d| d.message == "Unexpected `}`; expected an expression.")
        .expect("the `}` refusal");
    assert_eq!(d.code, "E001");
    assert_eq!(d.tip, "Write an expression here.");
}

#[test]
fn if_let_in_an_expression_gets_the_refusal_the_statement_gets() {
    for body in [
        "fn f(x: int?) -> int {\n  if let y = x { return y }\n  return 0\n}",
        "fn f(x: int?) -> int {\n  let z = if let y = x { y } else { 0 }\n  return z\n}",
    ] {
        let p = parse(&format!("bench 1\n{body}\n"));
        let d = &p.diagnostics[0];
        assert_eq!(d.code, "E007", "{body:?}: {:?}", p.diagnostics);
        assert!(d.tip.contains("if <x> != none"), "{}", d.tip);
    }
    let p = parse("bench 1\nfn f(x: int?) -> int {\n  return if x != none { x } else { 0 }\n}\n");
    assert!(p.ok(), "{:?}", p.diagnostics);
}

#[test]
fn a_keyword_where_a_name_goes_is_called_a_keyword() {
    for (body, word) in [
        ("fn record(x: int) -> int { return x }", "record"),
        ("fn enum(x: int) -> int { return x }", "enum"),
        ("fn f() {\n  var record = 1\n}", "record"),
        ("let type: int = 1", "type"),
    ] {
        let p = parse(&format!("bench 1\n{body}\n"));
        let d = &p.diagnostics[0];
        assert_eq!(d.code, "E001", "{body:?}");
        assert!(
            d.message.contains(&format!("`{word}` is a keyword")),
            "{body:?}: {}",
            d.message
        );
        assert!(d.tip.contains("another name"), "{}", d.tip);
    }
    // a word that is no keyword is named as it was, and a keyword where something else goes is not called a name
    let (message, _) = refusal("fn f( { }");
    assert!(!message.contains("keyword"), "{message}");
}
