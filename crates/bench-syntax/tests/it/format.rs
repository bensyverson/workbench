//! The formatter: exact layouts, then the invariants over every source the parser's tests have:
//! idempotent, tree unchanged (spans stripped), every comment kept in order.

use crate::common;

use bench_syntax::format::format;
use bench_syntax::lexer::TokenKind;
use bench_syntax::parse;
use common::{big_stack, dump, goldens, mutate};
use wb_base::{Rng, Value};

fn fmt(src: &str) -> String {
    format(src).unwrap_or_else(|d| panic!("{src:?} does not parse: {d:?}"))
}

// ---- exact layouts ----

#[test]
fn a_function_gets_spaces_indent_and_a_blank_line_after_the_header() {
    assert_eq!(
        fmt("bench 1\nfn f(a:int,b:int)->int{return a+b}\n"),
        "bench 1\n\nfn f(a: int, b: int) -> int {\n  return a + b\n}\n"
    );
}

#[test]
fn a_generic_record_keeps_its_type_parameter() {
    // The kit `view` package's `Value<T>` (`[gen.functions-only]`); the checker refuses one elsewhere.
    assert_eq!(
        fmt("bench 1\nexport record Value<T>{value:T}\n"),
        "bench 1\n\nexport record Value<T> { value: T }\n"
    );
}

#[test]
fn an_empty_block_is_braces_and_function_bodies_always_break() {
    assert_eq!(
        fmt("bench 1\nfn f(x: int) { return }\nfn g() {}\n"),
        "bench 1\n\nfn f(x: int) {\n  return\n}\n\nfn g() {}\n"
    );
}

// ---- one-line blocks ----

/// `body` as the sole statement of `f`, formatted, without the header and the `fn` lines.
fn inner(body: &str) -> String {
    let out = fmt(&format!("bench 1\nfn f() {{\n{body}\n}}\n"));
    let lines: Vec<&str> = out.lines().collect();
    let mut s = lines[3..lines.len() - 1].join("\n");
    s.push('\n');
    s.replace("\n  ", "\n").trim_start_matches("  ").to_string()
}

#[test]
fn a_short_one_statement_block_prints_on_one_line_for_every_simple_statement() {
    assert_eq!(inner("if x == none {\nreturn y\n}"), "if x == none { return y }\n");
    assert_eq!(inner("if a {\nreturn\n}"), "if a { return }\n");
    assert_eq!(inner("while a {\nbreak\n}"), "while a { break }\n");
    assert_eq!(inner("for x in xs {\ncontinue\n}"), "for x in xs { continue }\n");
    assert_eq!(inner("if a {\nfail(\"no\")\n}"), "if a { fail(\"no\") }\n");
    assert_eq!(inner("if a {\nn = 1\n}"), "if a { n = 1 }\n");
    assert_eq!(inner("if a {\nn += 1\n}"), "if a { n += 1 }\n");
    assert_eq!(inner("for x in xs {\nf(x)\n}"), "for x in xs { f(x) }\n");
}

#[test]
fn a_match_arm_block_and_a_lambda_block_print_on_one_line() {
    assert_eq!(
        inner("match t {\n.a(v) => {\nreturn v\n}\n.b => {\nf()\nreturn 0\n}\n}"),
        "match t {\n  .a(v) => { return v }\n  .b => {\n    f()\n    return 0\n  }\n}\n"
    );
    assert_eq!(
        inner("let y = xs.map((x) => {\nreturn x+1\n})"),
        "let y = xs.map((x) => { return x + 1 })\n"
    );
}

#[test]
fn a_block_that_is_not_one_simple_statement_breaks() {
    assert_eq!(
        inner("if a {\nreturn 1\nreturn 2\n}"),
        "if a {\n  return 1\n  return 2\n}\n"
    );
    assert_eq!(inner("if a {\nlet z = 1\n}"), "if a {\n  let z = 1\n}\n");
    assert_eq!(inner("if a {\nif b { return }\n}"), "if a {\n  if b { return }\n}\n");
    assert_eq!(
        inner("for x in xs {\nwhile b { break }\n}"),
        "for x in xs {\n  while b { break }\n}\n"
    );
    assert_eq!(inner("if a {\nf(g)\ng(h)\n}"), "if a {\n  f(g)\n  g(h)\n}\n");
}

#[test]
fn a_statement_that_has_lines_of_its_own_keeps_its_block_broken() {
    assert_eq!(
        inner("if a {\nxs.each((x) => {\nreturn x+1\nreturn x\n})\n}"),
        "if a {\n  xs.each((x) => {\n    return x + 1\n    return x\n  })\n}\n"
    );
    assert_eq!(
        inner("if a {\nreturn match t { .a => 1\n_ => 2 }\n}"),
        "if a {\n  return match t {\n    .a => 1\n    _ => 2\n  }\n}\n"
    );
}

#[test]
fn a_lambda_block_too_long_for_a_line_still_hugs_the_parentheses() {
    let w = "w".repeat(100);
    assert_eq!(
        inner(&format!("let y = f(a, (x) => {{\nreturn x + {w}\n}})")),
        format!("let y = f(a, (x) => {{\n  return x + {w}\n}})\n")
    );
    assert_eq!(
        inner("if a {\nxs.each((x) => {\nreturn x\n})\n}"),
        "if a {\n  xs.each((x) => { return x })\n}\n"
    );
}

#[test]
fn a_comment_anywhere_inside_the_braces_breaks_the_block() {
    assert_eq!(inner("if a { // why\nreturn 1\n}"), "if a {\n  // why\n  return 1\n}\n");
    assert_eq!(inner("if a {\nreturn 1 // why\n}"), "if a {\n  return 1 // why\n}\n");
    assert_eq!(
        inner("if a {\nreturn 1\n// why\n}"),
        "if a {\n  return 1\n  // why\n}\n"
    );
    assert_eq!(
        inner("if a {\nf(1, // why\n2)\n}"),
        "if a {\n  f(\n    1, // why\n    2,\n  )\n}\n"
    );
    assert_eq!(inner("if a { return 1 } // after"), "if a { return 1 } // after\n");
}

/// `if c { return v }` as a statement in `f`, indent 2: padded with a name so the line is `len` wide.
fn guard_of_width(len: usize) -> String {
    let base = "  if c { return v }".len();
    format!(
        "bench 1\nfn f() {{\nif c {{ return {} }}\n}}\n",
        "v".repeat(1 + len - base)
    )
}

#[test]
fn the_one_line_form_fits_up_to_exactly_the_width() {
    let fits = fmt(&guard_of_width(120));
    assert_eq!(fits.lines().nth(3).unwrap().len(), 120);
    assert!(fits.contains(" { return v"), "{fits}");
    assert_eq!(fits.lines().count(), 5, "{fits}");
    let over = fmt(&guard_of_width(121));
    assert_eq!(over.lines().count(), 7, "{over}");
    assert!(over.contains("if c {\n    return v"), "{over}");
}

#[test]
fn an_else_chain_fits_as_one_line_up_to_exactly_the_width() {
    let chain = |n: usize| {
        format!(
            "bench 1\nfn f() {{\nif c {{ return {} }} else {{ return 2 }}\n}}\n",
            "v".repeat(n)
        )
    };
    let base = "  if c { return  } else { return 2 }".len();
    let fits = fmt(&chain(120 - base));
    let over = fmt(&chain(121 - base));
    assert_eq!(fits.lines().nth(3).unwrap().len(), 120, "{fits}");
    assert!(fits.lines().nth(3).unwrap().ends_with(" } else { return 2 }"), "{fits}");
    assert!(over.lines().nth(3).unwrap().ends_with("if c {"), "{over}");
    assert!(over.contains("\n  } else {\n    return 2\n  }"), "{over}");
}

#[test]
fn an_else_chain_is_laid_out_as_one_when_every_branch_fits_all_print_on_one_line() {
    assert_eq!(
        inner("if a {\nreturn 1\n} else if b {\nreturn 2\n} else {\nreturn 3\n}"),
        "if a { return 1 } else if b { return 2 } else { return 3 }\n"
    );
}

#[test]
fn an_else_chain_with_a_branch_that_cannot_be_one_line_breaks_every_branch() {
    assert_eq!(
        inner("if a {\nreturn 1\n} else {\nreturn 2\nreturn 3\n}"),
        "if a {\n  return 1\n} else {\n  return 2\n  return 3\n}\n"
    );
    assert_eq!(
        inner("if a {\nreturn 1\n} else if b {\nlet z = 1\n} else {\nreturn 3\n}"),
        "if a {\n  return 1\n} else if b {\n  let z = 1\n} else {\n  return 3\n}\n"
    );
}

#[test]
fn an_else_chain_whose_line_is_too_long_breaks_every_branch() {
    let w = "w".repeat(40);
    let got = inner(&format!(
        "if a {{\nreturn {w}\n}} else if b {{\nreturn {w}\n}} else {{\nreturn {w}\n}}"
    ));
    assert_eq!(
        got,
        format!("if a {{\n  return {w}\n}} else if b {{\n  return {w}\n}} else {{\n  return {w}\n}}\n")
    );
}

#[test]
fn a_comment_in_one_branch_breaks_the_whole_chain() {
    assert_eq!(
        inner("if a {\nreturn 1\n} else {\n// why\nreturn 2\n}"),
        "if a {\n  return 1\n} else {\n  // why\n  return 2\n}\n"
    );
}

#[test]
fn else_if_chains_stay_on_the_closing_brace_line() {
    assert_eq!(
        fmt("bench 1\nfn f(x: int) {\nif x > 0 {\nreturn\n} else if x < 0 {\nreturn\n} else {\nreturn\n}\n}\n"),
        fmt("bench 1\nfn f(x: int) {\nif x > 0 { return } else if x < 0 { return } else { return }\n}\n")
    );
}

#[test]
fn blank_lines_are_kept_once_and_never_at_the_edges_of_a_block() {
    assert_eq!(
        fmt("bench 1\nfn f() {\n\n  let a = 1\n\n\n\n  let b = 2\n  let c = 3\n\n}\n"),
        "bench 1\n\nfn f() {\n  let a = 1\n\n  let b = 2\n  let c = 3\n}\n"
    );
}

#[test]
fn functions_are_set_apart_but_one_line_declarations_stay_together() {
    assert_eq!(
        fmt("bench 1\nlet A = 1\nlet B = 2\nfn f() {}\nfn g() {}\nenum E { a }\n"),
        "bench 1\n\nlet A = 1\nlet B = 2\n\nfn f() {}\n\nfn g() {}\n\nenum E { a }\n"
    );
}

#[test]
fn uses_come_first_and_one_blank_line_follows_them() {
    assert_eq!(
        fmt("bench 1\nuse \"a.bench\" {f,g as h}\nuse b\nlet A = 1\n"),
        "bench 1\n\nuse \"a.bench\" { f, g as h }\nuse b\n\nlet A = 1\n"
    );
}

#[test]
fn a_record_is_one_line_when_it_fits_and_one_field_per_line_with_a_trailing_comma_when_not() {
    assert_eq!(
        fmt("bench 1\nrecord P {\n  x: f64,\n  y: f64,\n}\n"),
        "bench 1\n\nrecord P { x: f64, y: f64 }\n"
    );
    let long = "bench 1\nrecord R { alpha_field_one: [String: String], alpha_field_two: [String: String], alpha_field_three: [String: String], four: int }\n";
    assert_eq!(
        fmt(long),
        "bench 1\n\nrecord R {\n  alpha_field_one: [String: String],\n  alpha_field_two: [String: String],\n  alpha_field_three: [String: String],\n  four: int,\n}\n"
    );
}

#[test]
fn unions_enums_and_defaults_print_in_one_style() {
    assert_eq!(
        fmt("bench 1\nunion U{a(x:int,y:int=1),b,c()}\nenum E{p,q}\nrecord R{n:int=0,s:String?}\n"),
        "bench 1\n\nunion U { a(x: int, y: int = 1), b, c }\nenum E { p, q }\nrecord R { n: int = 0, s: String? }\n"
    );
}

#[test]
fn a_long_call_breaks_one_argument_per_line_with_a_trailing_comma() {
    let src = "bench 1\nfn f() {\nlet x = someFunction(argumentNumberOne, argumentNumberTwo, argumentNumberThree, argumentNumberFour, argumentNumberFive)\n}\n";
    assert_eq!(
        fmt(src),
        "bench 1\n\nfn f() {\n  let x = someFunction(\n    argumentNumberOne,\n    argumentNumberTwo,\n    argumentNumberThree,\n    argumentNumberFour,\n    argumentNumberFive,\n  )\n}\n"
    );
}

#[test]
fn a_lone_call_or_list_argument_hugs_the_parentheses() {
    let long = "x".repeat(110);
    let src = format!("bench 1\nfn f() {{\nout.push(P(index: i, message: \"{long}\"))\nout.push([1, 2])\n}}\n");
    assert_eq!(
        fmt(&src),
        format!(
            "bench 1\n\nfn f() {{\n  out.push(P(\n    index: i,\n    message: \"{long}\",\n  ))\n  out.push([1, 2])\n}}\n"
        )
    );
}

#[test]
fn a_block_lambda_in_a_call_hugs_the_parentheses() {
    assert_eq!(
        fmt("bench 1\nfn f() {\nlet y = xs.map((x) => {\nlet z = x+1\nreturn z\n})\n}\n"),
        "bench 1\n\nfn f() {\n  let y = xs.map((x) => {\n    let z = x + 1\n    return z\n  })\n}\n"
    );
}

// ---- call chains ----

#[test]
fn a_call_chain_too_long_for_the_width_breaks_one_step_per_line() {
    // The Grotesk Program's builder chain: the head keeps the first line, each `.step(args)` the
    // one more, indented one level ([lines.statements] lets a line start with `.`).
    let src = "bench 1\n\nlet p = Face().xHeight(500.0).capHeight(700.0).ascender(750.0).descender(-200.0).stem(84.0).contrast(0.12).roundness(0.7).width(1.0).slant(0.0).overshoot(12.0).serif(0.0).bearing(50.0).tracking(0.0)\n";
    assert_eq!(
        fmt(src),
        "bench 1\n\nlet p = Face()\n  .xHeight(500.0)\n  .capHeight(700.0)\n  .ascender(750.0)\n  .descender(-200.0)\n  .stem(84.0)\n  .contrast(0.12)\n  .roundness(0.7)\n  .width(1.0)\n  .slant(0.0)\n  .overshoot(12.0)\n  .serif(0.0)\n  .bearing(50.0)\n  .tracking(0.0)\n"
    );
}

#[test]
fn a_call_chain_that_fits_stays_on_one_line() {
    let src = "bench 1\n\nlet p = Face().xHeight(500.0).capHeight(700.0).ascender(750.0)\n";
    assert_eq!(fmt(src), src);
}

#[test]
fn formatting_a_broken_chain_twice_changes_nothing() {
    let src = "bench 1\n\nlet p = Face().xHeight(500.0).capHeight(700.0).ascender(750.0).descender(-200.0).stem(84.0).contrast(0.12).roundness(0.7).width(1.0)\n";
    let once = fmt(src);
    assert!(once.contains("let p = Face()\n  .xHeight(500.0)\n"), "{once}");
    assert_eq!(fmt(&once), once);
}

#[test]
fn a_comment_between_steps_keeps_its_place_and_one_after_the_last_trails_it() {
    // A `//` comment runs to the line's end, so a comment between two steps breaks the chain;
    // the comment stays between the steps it was written between.
    let src = "bench 1\n\nlet p = Face()\n  .alpha(1)\n  // why\n  .beta(2) // and why\n";
    assert_eq!(fmt(src), src);
    assert!(holds("a commented chain", src).is_ok());
}

#[test]
fn a_comment_between_the_head_and_the_first_step_keeps_its_place() {
    let src = "bench 1\n\nlet p = Face()\n  // about the head\n  .alpha(1).beta(2)\n";
    assert_eq!(
        fmt(src),
        "bench 1\n\nlet p = Face()\n  // about the head\n  .alpha(1)\n  .beta(2)\n"
    );
}

#[test]
fn a_demoted_doc_comment_trailing_a_step_stays_a_comment_and_the_tree_is_the_same() {
    // `///` after a token is a plain comment. Written at a step's line end it trails that step
    // (a chain comment stays where it was written), which keeps it the plain comment it is: on a
    // line of its own between steps it would still document nothing (a step is no declaration).
    let src = "bench 1\n\nlet p = Face().alpha(1) /// why\n  .beta(2)\n";
    let out = fmt(src);
    assert!(
        out.contains("  .alpha(1) /// why\n  .beta(2)\n"),
        "the comment lost its place at the step it trails:\n{out}"
    );
    assert_eq!(fmt(&out), out);
    assert!(bench_syntax::format::same_tree(src, &out));
}

#[test]
fn a_chain_as_a_call_argument_breaks_inside_the_hugging_parentheses() {
    let src = "bench 1\n\nlet p = draw(Face().alphaValue(11).betaValue(22).gammaValue(33).deltaValue(44).epsilonValue(55).zetaValue(66).thetaValue(77))\n";
    assert_eq!(
        fmt(src),
        "bench 1\n\nlet p = draw(Face()\n  .alphaValue(11)\n  .betaValue(22)\n  .gammaValue(33)\n  .deltaValue(44)\n  .epsilonValue(55)\n  .zetaValue(66)\n  .thetaValue(77))\n"
    );
}

#[test]
fn a_chain_in_a_return_breaks_at_the_steps() {
    let src = "bench 1\n\nfn f() -> Face {\n  return Face().alphaValue(11).betaValue(22).gammaValue(33).deltaValue(44).epsilonValue(55).zetaValue(66).thetaValue(77).iotaValue(88)\n}\n";
    assert_eq!(
        fmt(src),
        "bench 1\n\nfn f() -> Face {\n  return Face()\n    .alphaValue(11)\n    .betaValue(22)\n    .gammaValue(33)\n    .deltaValue(44)\n    .epsilonValue(55)\n    .zetaValue(66)\n    .thetaValue(77)\n    .iotaValue(88)\n}\n"
    );
}

#[test]
fn a_chain_in_a_one_line_block_breaks_the_block() {
    let src = "bench 1\nfn f() {\n  if c { return Face().alphaValue(11).betaValue(22).gammaValue(33).deltaValue(44).epsilonValue(55).zetaValue(66).thetaValue(77) }\n}\n";
    assert_eq!(
        fmt(src),
        "bench 1\n\nfn f() {\n  if c {\n    return Face()\n      .alphaValue(11)\n      .betaValue(22)\n      .gammaValue(33)\n      .deltaValue(44)\n      .epsilonValue(55)\n      .zetaValue(66)\n      .thetaValue(77)\n  }\n}\n"
    );
}

#[test]
fn a_single_call_with_no_chain_is_unchanged() {
    // A call alone, and a call whose callee is a member of a name rather than of a call: neither
    // is a chain. A long one still breaks its argument list, as before.
    let src = "bench 1\n\nlet f = Face()\nlet g = shape.mesh(1)\n";
    assert_eq!(fmt(src), src);
    let src = "bench 1\n\nlet g = shapeMeshMethodName(argumentNumberOne, argumentNumberTwo, argumentNumberThree, argumentNumberFour, argumentNumberFive, argumentNumberSix)\n";
    assert_eq!(
        fmt(src),
        "bench 1\n\nlet g = shapeMeshMethodName(\n  argumentNumberOne,\n  argumentNumberTwo,\n  argumentNumberThree,\n  argumentNumberFour,\n  argumentNumberFive,\n  argumentNumberSix,\n)\n"
    );
}

#[test]
fn a_chain_breaks_from_its_innermost_call_and_a_member_callee_alone_is_not_a_chain() {
    // `a.b()` is a call on a member of a name: not a chain. `a.b().c()...` is a chain whose head
    // is the innermost call, `a.b()`.
    assert_eq!(fmt("bench 1\n\nlet x = a.b()\n"), "bench 1\n\nlet x = a.b()\n");
    let src = "bench 1\n\nlet x = a.b().alphaValue(11).betaValue(22).gammaValue(33).deltaValue(44).epsilonValue(55).zetaValue(66).thetaValue(77).iotaValue(88)\n";
    assert_eq!(
        fmt(src),
        "bench 1\n\nlet x = a.b()\n  .alphaValue(11)\n  .betaValue(22)\n  .gammaValue(33)\n  .deltaValue(44)\n  .epsilonValue(55)\n  .zetaValue(66)\n  .thetaValue(77)\n  .iotaValue(88)\n"
    );
}

#[test]
fn optional_chain_steps_break_like_plain_ones() {
    // [lines.statements] continues a statement at a line starting with `.` or `?.`.
    let src = "bench 1\n\nlet p = a?.alphaValue(11)?.betaValue(22)?.gammaValue(33)?.deltaValue(44)?.epsilonValue(55)?.zetaValue(66)?.thetaValue(77)\n";
    assert_eq!(
        fmt(src),
        "bench 1\n\nlet p = a?.alphaValue(11)\n  ?.betaValue(22)\n  ?.gammaValue(33)\n  ?.deltaValue(44)\n  ?.epsilonValue(55)\n  ?.zetaValue(66)\n  ?.thetaValue(77)\n"
    );
}

#[test]
fn a_comment_trailing_a_chain_step_stays_on_that_steps_line() {
    // A comment written at a step's line's end is about that step, not the next one: it stays on
    // that line, and the chain breaks so it can (a // comment runs to the line's end).
    let src = "bench 1\n\nlet p = Face()\n  .one(1) // t1\n  .two(2) // t2\n";
    assert_eq!(fmt(src), src);
    assert!(holds("trailing comments on chain steps", src).is_ok());
}

#[test]
fn a_comment_trailing_the_chain_head_stays_on_the_heads_line() {
    let src = "bench 1\n\nlet p = Face() // a\n  .one(1)\n  .two(2)\n";
    assert_eq!(fmt(src), src);
    assert!(holds("a head-line comment", src).is_ok());
}

#[test]
fn a_trailing_comment_on_a_step_of_a_flat_chain_breaks_the_chain_and_stays() {
    let src = "bench 1\n\nlet p = Face().one(1) // t1\n  .two(2)\n";
    assert_eq!(fmt(src), "bench 1\n\nlet p = Face()\n  .one(1) // t1\n  .two(2)\n");
}

#[test]
fn a_chain_with_a_match_head_breaks_one_step_per_line() {
    // The head has lines of its own, so the chain cannot stay flat: a flat tail after the match's
    // last line would run past the width unmeasured (fits stops at the first hard line).
    let src = "bench 1\n\nlet p = match x {\n  .a => 1\n  _ => 2\n}.step0(1).step1(2)\n";
    let out = fmt(src);
    assert_eq!(
        out,
        "bench 1\n\nlet p = match x {\n  .a => 1\n  _ => 2\n}\n  .step0(1)\n  .step1(2)\n"
    );
    assert!(holds("a chain with a match head", src).is_ok());
    let steps: String = (0..12).map(|i| format!(".step{i}(0000000{i})")).collect();
    let long = format!("bench 1\n\nlet p = match x {{\n  .a => 1\n  _ => 2\n}}{steps}\n");
    let out = fmt(&long);
    assert!(out.lines().all(|l| l.chars().count() <= 120), "{out}");
    assert!(holds("a long chain with a match head", &long).is_ok());
}

#[test]
fn a_chain_with_a_block_lambda_step_breaks_one_step_per_line() {
    let src = "bench 1\n\nlet p = Face().each((x) => {\nreturn x\nreturn x\n}).next(2)\n";
    let out = fmt(src);
    assert_eq!(
        out,
        "bench 1\n\nlet p = Face()\n  .each((x) => {\n    return x\n    return x\n  })\n  .next(2)\n"
    );
    assert!(holds("a chain with a block lambda step", src).is_ok());
}

#[test]
fn a_chain_with_a_one_line_block_lambda_step_never_lets_its_tail_pass_the_width() {
    // The lambda's body may print with lines of its own; the steps after it must take lines of
    // their own too, or the tail runs past the width after the closing brace.
    let steps: String = (0..20).map(|i| format!(".step{i}(0000000{i})")).collect();
    let src = format!("bench 1\n\nlet p = Face().each((x) => {{ return x }}){steps}\n");
    let out = fmt(&src);
    assert!(out.lines().all(|l| l.chars().count() <= 120), "{out}");
    assert!(out.contains("let p = Face()\n"), "{out}");
    assert!(holds("a one-line block lambda step", &src).is_ok());
}

#[test]
fn a_chain_on_an_enum_case_head_breaks_after_the_case() {
    // The case constructor is the head and every .step(...) after it a step, so the first step
    // does not keep its place on the head line.
    let src = "bench 1\n\nlet p = .circle(3).step0(00000000).step1(00000001).step2(00000002).step3(00000003).step4(00000004).step5(00000005).step6(00000006).step7(00000007)\n";
    let out = fmt(src);
    assert!(
        out.starts_with("bench 1\n\nlet p = .circle(3)\n  .step0(00000000)\n  .step1(00000001)\n"),
        "{out}"
    );
    assert!(holds("a chain on an enum-case head", src).is_ok());
}

#[test]
fn a_broken_chain_in_an_if_condition_hangs_deeper_than_the_body() {
    let src = "bench 1\n\nfn f() {\nif Face().stepOne(1).stepTwo(2).stepThree(3).stepFour(4).stepFive(5).stepSix(6).stepSeven(7).stepEight(8).stepNine(9).stepTen(10) {\nreturn\n}\n}\n";
    let out = fmt(src);
    assert!(
        out.contains("  if Face()\n      .stepOne(1)\n") && out.contains("      .stepTen(10) {\n    return\n  }"),
        "{out}"
    );
    assert!(holds("a chain in an if condition", src).is_ok());
}
#[test]
fn a_chain_in_a_match_arm_breaks_and_the_next_arm_stays_an_arm() {
    // A line starting with `.` in a match body is a new arm only when its pattern is followed by
    // `=>` or `,` ([settle.lex-arms]); a step line continues the chain.
    let src = "bench 1\n\nfn f(r: Face) -> int {\n  return match r {\n    .ok(v) => Face().alphaValue(11).betaValue(22).gammaValue(33).deltaValue(44).epsilonValue(55).zetaValue(66).thetaValue(77)\n    .failed(e) => 0\n  }\n}\n";
    assert_eq!(
        fmt(src),
        "bench 1\n\nfn f(r: Face) -> int {\n  return match r {\n    .ok(v) => Face()\n      .alphaValue(11)\n      .betaValue(22)\n      .gammaValue(33)\n      .deltaValue(44)\n      .epsilonValue(55)\n      .zetaValue(66)\n      .thetaValue(77)\n    .failed(e) => 0\n  }\n}\n"
    );
}

#[test]
fn a_step_with_a_long_argument_list_breaks_inside_its_parentheses() {
    let src = format!(
        "bench 1\n\nlet p = Face().kern(pair: \"AV\", value: {})
\n",
        "x".repeat(100)
    );
    assert_eq!(
        fmt(&src),
        format!(
            "bench 1\n\nlet p = Face()\n  .kern(\n    pair: \"AV\",\n    value: {},\n  )\n",
            "x".repeat(100)
        )
    );
}

#[test]
fn a_step_with_a_block_lambda_takes_its_own_line_and_breaks_the_chain() {
    // A step with lines of its own (a block lambda) forces the break: fits stops at the first
    // hard line, so a flat tail after one would run past the width unmeasured. The lambda's own
    // line still hugs as before; only the chain around it changes.
    let src = "bench 1\n\nlet p = Face().each((x) => {\nreturn x + 1\nreturn x\n}).next(2)\n";
    assert_eq!(
        fmt(src),
        "bench 1\n\nlet p = Face()\n  .each((x) => {\n    return x + 1\n    return x\n  })\n  .next(2)\n"
    );
}

#[test]
fn a_chain_of_exactly_the_width_stays_on_one_line_and_one_column_over_breaks() {
    // `let p = Face().<name>(1)` is 21 columns plus the name; at 120 the chain fits, at 121 it
    // breaks and the step's own line has room.
    let name = "s".repeat(102);
    let fits = format!("bench 1\n\nlet p = Face().{name}(1)\n");
    assert_eq!(fits.len(), "bench 1\n\n".len() + 120 + 1);
    assert_eq!(fmt(&fits), fits);
    let over = format!("bench 1\n\nlet p = Face().{name}s(1)\n");
    assert_eq!(fmt(&over), format!("bench 1\n\nlet p = Face()\n  .{name}s(1)\n"));
}

#[test]
fn a_fifty_step_chain_breaks_one_step_per_line_and_formats_to_itself() {
    let steps: String = (1..=49).map(|i| format!(".step{i}({i})")).collect();
    let src = format!("bench 1\n\nlet p = Face(){steps}\n");
    let once = fmt(&src);
    assert!(once.starts_with("bench 1\n\nlet p = Face()\n  .step1(1)\n"), "{once}");
    assert_eq!(once.lines().count(), 52, "{once}");
    assert_eq!(fmt(&once), once);
    assert!(holds("a fifty step chain", &src).is_ok());
}

#[test]
fn field_and_index_chains_are_not_call_chains_and_stay_on_one_line() {
    // The rule is for call chains; other left-nested postfix forms keep the old layout.
    let src = format!("bench 1\n\nlet x = a.{}\n", "fieldWithALongName".repeat(8));
    assert_eq!(fmt(&src), src);
    let src = format!("bench 1\n\nlet x = a{}\n", "[0]".repeat(30));
    assert_eq!(fmt(&src), src);
}

#[test]
fn the_grotesk_chains_written_one_step_per_line_format_to_themselves() {
    // The bar: a file whose chains were written one step per line gives back the same text.
    let mut files = files_under("examples/grotesk/packages/grotesk/refusals");
    files.push((
        "examples/grotesk/grotesk.bench".to_string(),
        std::fs::read_to_string(goldens::repo_root().join("examples/grotesk/grotesk.bench"))
            .expect("read grotesk.bench"),
    ));
    assert!(files.len() >= 7, "only {} files", files.len());
    for (name, src) in &files {
        assert_eq!(fmt(src), src.as_str(), "{name} does not format to itself");
        assert!(holds(name, src).is_ok(), "{name}");
    }
}

#[test]
fn match_arms_each_take_a_line_and_a_binder_that_repeats_its_field_is_shortened() {
    assert_eq!(
        fmt("bench 1\nfn f(t: T) -> int {\nreturn match t { .a(x: x) => 1\n.b, .c => 2\n_ => 3 }\n}\n"),
        "bench 1\n\nfn f(t: T) -> int {\n  return match t {\n    .a(x) => 1\n    .b, .c => 2\n    _ => 3\n  }\n}\n"
    );
}

#[test]
fn a_one_item_tuple_keeps_its_comma_and_a_double_negative_keeps_its_space() {
    assert_eq!(
        fmt("bench 1\nlet T = (1,)\nlet N = - -x\n"),
        "bench 1\n\nlet T = (1,)\nlet N = - -x\n"
    );
}

#[test]
fn strings_are_kept_byte_for_byte() {
    let src = "bench 1\n\nlet S = \"a  {x:.2}  b\"\n";
    assert_eq!(fmt(src), src);
}

// ---- comments ----

#[test]
fn comments_stay_where_they_are_and_trailing_ones_stay_on_their_line() {
    let src = "bench 1  // edition\n\n// about the file\n\n/// Adds.\n// aside\nfn f() {\n  // first\n  let a = 1   // one\n\n  // last\n}\n// the end\n";
    assert_eq!(
        fmt(src),
        "bench 1 // edition\n\n// about the file\n\n/// Adds.\n// aside\nfn f() {\n  // first\n  let a = 1 // one\n\n  // last\n}\n// the end\n"
    );
}

#[test]
fn a_comment_inside_a_list_breaks_it_and_each_item_keeps_its_own() {
    let src = "bench 1\nlet L = [\n  1, // one\n  // two\n  2,\n  3\n  // tail\n]\n";
    assert_eq!(
        fmt(src),
        "bench 1\n\nlet L = [\n  1, // one\n  // two\n  2,\n  3,\n  // tail\n]\n"
    );
}

#[test]
fn comments_in_declarations_and_match_arms_survive() {
    let src = "bench 1\nrecord R {\n  // x\n  x: int, // the x\n  y: int\n}\nfn f(t: T) {\n  match t {\n    // a\n    .a => {} // is a\n    .b => {}\n  }\n}\n";
    assert_eq!(
        fmt(src),
        "bench 1\n\nrecord R {\n  // x\n  x: int, // the x\n  y: int,\n}\n\nfn f(t: T) {\n  match t {\n    // a\n    .a => {} // is a\n    .b => {}\n  }\n}\n"
    );
}

#[test]
fn a_comment_in_the_middle_of_an_expression_moves_after_its_statement() {
    let src = "bench 1\nfn f() {\n  let a = 1 +\n    // why\n    2\n  let b = 3\n}\n";
    let out = fmt(src);
    assert_eq!(out, "bench 1\n\nfn f() {\n  let a = 1 + 2\n  // why\n  let b = 3\n}\n");
}

#[test]
fn a_file_that_does_not_parse_is_refused_with_its_diagnostics() {
    let d = format("bench 1\nfn f( {\n").unwrap_err();
    assert!(!d.is_empty());
    assert!(format("fn f() {}\n").is_err(), "the edition line is missing");
}

// ---- the guard: the output must parse to the tree the input did ----

#[test]
fn same_tree_ignores_layout_and_sees_meaning() {
    use bench_syntax::format::same_tree;
    let a = "bench 1\nfn f(a: int) -> int { return a + 1 }\n";
    let b = "bench 1\n\n\nfn f(a:int)->int{\n return a+1\n}\n";
    assert!(same_tree(a, b));
    assert!(same_tree(a, &fmt(a)));
    assert!(!same_tree(a, "bench 1\nfn f(a: int) -> int { return a - 1 }\n"));
    assert!(!same_tree(a, "bench 1\nfn f(a: int) -> int { return a + 2 }\n"));
    assert!(
        !same_tree(a, "bench 1\nfn f(a: int) -> int { return a +\n"),
        "an output that does not parse differs"
    );
}

// ---- invariants ----

fn strip(v: &Value) -> Value {
    match v {
        Value::Array(a) => Value::Array(a.iter().map(strip).collect()),
        Value::Object(o) => Value::object(
            o.iter()
                .filter(|(k, _)| *k != "range" && *k != "loc")
                .map(|(k, v)| (k.as_str(), strip(v))),
        ),
        other => other.clone(),
    }
}

/// The tree with spans stripped.
fn shape(src: &str) -> Value {
    let p = parse(src);
    strip(dump::dump(src, &p).get("tree").expect("a tree"))
}

fn comments(src: &str) -> Vec<String> {
    parse(src)
        .tokens
        .iter()
        .filter(|t| matches!(t.kind, TokenKind::Comment | TokenKind::DocComment))
        .map(|t| {
            let text = src[t.start..t.end].trim_end_matches('\r');
            if t.kind == TokenKind::DocComment {
                text.to_string()
            } else {
                text.trim_end().to_string()
            }
        })
        .collect()
}

/// Everything the invariants promise, for one source that parses.
fn holds(name: &str, src: &str) -> Result<(), String> {
    let once = format(src).map_err(|d| format!("{name}: parses but is refused: {d:?}"))?;
    let twice = format(&once).map_err(|d| format!("{name}: its output does not parse: {d:?}\n{once}"))?;
    if once != twice {
        let at = once.bytes().zip(twice.bytes()).take_while(|(a, b)| a == b).count();
        return Err(format!(
            "{name}: not idempotent, first difference at byte {at}\n--- once\n{once}\n--- twice\n{twice}"
        ));
    }
    if shape(src) != shape(&once) {
        return Err(format!("{name}: the tree changed\n{once}"));
    }
    if comments(src) != comments(&once) {
        return Err(format!(
            "{name}: comments changed\n  before {:?}\n  after  {:?}",
            comments(src),
            comments(&once)
        ));
    }
    if once.lines().any(|l| l.ends_with([' ', '\t'])) && !comments(src).iter().any(|c| c.ends_with([' ', '\t'])) {
        return Err(format!("{name}: trailing whitespace\n{once}"));
    }
    if !once.ends_with('\n') || once.ends_with("\n\n") || once.contains('\r') {
        return Err(format!("{name}: must end in one newline and use only \\n"));
    }
    Ok(())
}

fn all(sources: impl IntoIterator<Item = (String, String)>) -> usize {
    let mut n = 0;
    for (name, src) in sources {
        if !parse(&src).ok() {
            continue;
        }
        n += 1;
        if let Err(e) = holds(&name, &src) {
            panic!("{e}");
        }
    }
    n
}

#[test]
fn the_corpus_holds() {
    big_stack(|| {
        let n = all(goldens::corpus().into_iter().map(|c| (c.path, c.source)));
        assert!(n >= 26, "only {n} corpus files parse (the module legs are in it)");
    });
}

#[test]
fn the_parsers_test_strings_hold() {
    big_stack(|| {
        let n = all(goldens::test_strings()
            .into_iter()
            .enumerate()
            .map(|(i, (s, _))| (format!("string {i}"), s)));
        assert!(n >= 100, "only {n} test strings parse");
    });
}

fn files_under(dir: &str) -> Vec<(String, String)> {
    let root = goldens::repo_root().join(dir);
    let mut out = Vec::new();
    for e in std::fs::read_dir(&root).unwrap_or_else(|e| panic!("{}: {e}", root.display())) {
        let p = e.expect("entry").path();
        if p.extension().is_some_and(|x| x == "bench") {
            out.push((
                p.display().to_string(),
                std::fs::read_to_string(&p).expect("read a .bench file"),
            ));
        }
    }
    out
}

#[test]
fn the_ports_hold() {
    big_stack(|| {
        let mut files = files_under("crates/bench-eval/tests/ports");
        files.extend(files_under("crates/wb-core/tests/fixtures"));
        let n = all(files);
        assert!(n >= 4, "only {n} port files parse");
    });
}

#[test]
fn the_mutants_that_parse_hold() {
    big_stack(|| {
        let (corpus, strings, golden) = (goldens::corpus(), goldens::test_strings(), goldens::mutants());
        let pool = goldens::pool(&corpus, &strings);
        let mutants = mutate::mutants(&pool, golden.seed, golden.count);
        let n = all(mutants.into_iter().enumerate().map(|(i, m)| (format!("mutant {i}"), m)));
        assert!(n >= 100, "only {n} mutants parse");
    });
}

/// A comment added at the end of a random line, or on a line of its own: always valid Bench, in
/// the places a hand-written comment is least expected (after `{`, inside a call, before `else`).
fn with_comments(src: &str, rng: &mut Rng) -> String {
    let mut out = String::new();
    let mut n = 0;
    for line in src.lines() {
        out.push_str(line);
        if rng.int(0, 5) == 0 {
            n += 1;
            out.push_str(&format!(" // t{n}"));
        }
        out.push('\n');
        if rng.int(0, 14) == 0 {
            n += 1;
            out.push_str(&format!("// own{n}\n"));
        }
    }
    out
}

#[test]
fn comments_added_anywhere_survive_in_order() {
    big_stack(|| {
        let (corpus, strings) = (goldens::corpus(), goldens::test_strings());
        let pool = goldens::pool(&corpus, &strings);
        let mut rng = Rng::new(4242);
        let mut n = 0;
        for round in 0..10 {
            for (i, src) in pool.iter().enumerate() {
                if !parse(src).ok() {
                    continue;
                }
                let commented = with_comments(src, &mut rng);
                if !parse(&commented).ok() {
                    continue;
                }
                n += 1;
                if let Err(e) = holds(&format!("commented {round}/{i}"), &commented) {
                    panic!("{e}\n--- source\n{commented}");
                }
            }
        }
        assert!(n >= 500, "only {n} commented sources parse");
    });
}

#[test]
fn comments_added_to_formatted_sources_with_one_line_blocks_survive_in_order() {
    big_stack(|| {
        let (corpus, strings) = (goldens::corpus(), goldens::test_strings());
        let pool: Vec<String> = goldens::pool(&corpus, &strings)
            .iter()
            .filter_map(|src| format(src).ok())
            .collect();
        assert!(
            pool.iter().any(|s| s.contains(" { return ")),
            "no one-line block in the pool"
        );
        let mut rng = Rng::new(777);
        let mut n = 0;
        for round in 0..10 {
            for (i, src) in pool.iter().enumerate() {
                let commented = with_comments(src, &mut rng);
                if !parse(&commented).ok() {
                    continue;
                }
                n += 1;
                if let Err(e) = holds(&format!("formatted+commented {round}/{i}"), &commented) {
                    panic!("{e}\n--- source\n{commented}");
                }
            }
        }
        assert!(n >= 500, "only {n} commented sources parse");
    });
}

#[test]
fn more_mutants_hold() {
    big_stack(|| {
        let (corpus, strings) = (goldens::corpus(), goldens::test_strings());
        let pool = goldens::pool(&corpus, &strings);
        let n = all(mutate::mutants(&pool, 9001, 20000)
            .into_iter()
            .enumerate()
            .map(|(i, m)| (format!("mutant 9001/{i}"), m)));
        assert!(n >= 500, "only {n} mutants parse");
    });
}

#[test]
fn what_the_formatter_does_not_parse_it_refuses() {
    for src in ["", "bench 2\n", "bench 1\nlet = \n", "bench 1\n/* c */\n"] {
        assert!(format(src).is_err(), "{src:?}");
    }
}

// ---- review (rev48-fmt) ----

#[test]
fn a_doc_comment_moved_out_of_an_expression_does_not_document_the_next_declaration() {
    // A trailing `///` is a plain comment; on a line of its own it is a doc. Moving it after its
    // statement must not make it the doc of what follows.
    for next in ["let B = 3", "record R { a: int }", "enum E { a }"] {
        let src = format!("bench 1\nlet A = 1 + /// why\n  2\n{next}\n");
        let out = fmt(&src);
        assert_eq!(shape(&src), shape(&out), "{out}");
        assert_eq!(fmt(&out), out);
    }
}

#[test]
fn a_comment_inside_the_header_or_a_use_line_is_stable() {
    for src in [
        "bench // cm\n 1\nfn f() {}\n",
        "bench 1\nuse pkg\nuse // cm\n \"x.bench\"\n",
        "bench 1\nuse pkg\nuse /// cm\n \"x.bench\"\nlet A = 1\n",
    ] {
        let once = fmt(src);
        assert_eq!(fmt(&once), once, "{src:?}");
        assert_eq!(shape(src), shape(&once));
    }
}

// ---- comments in a loop's header ----

/// The statement, commented in its header: formatted once, again unchanged, and the comment kept.
fn header_comment_holds(stmt: &str) {
    let src = format!("bench 1\nfn f() {{\n{stmt}\n}}\n");
    let out = fmt(&src);
    assert!(out.contains("cm"), "comment lost:\n{out}");
    assert_eq!(fmt(&out), out, "not idempotent:\n{out}");
}

#[test]
fn a_comment_in_a_loop_header_keeps_the_comment_and_formats_to_a_fixed_point() {
    header_comment_holds("for /// cm\n(a, _) in pairs { f() }");
    header_comment_holds("for _ in 0 ..< // cm\nn { f( ) }");
    header_comment_holds("while /// cm\nx { f() }");
    header_comment_holds("while x // cm\n{ break }");
    header_comment_holds("for x in xs // cm\n{ f(x) }");
    header_comment_holds("match t {\n.a => { for x in /// cm\nxs { f() } }\n}");
}

// ---- optional function types ----

#[test]
fn an_optional_function_type_keeps_its_parentheses_and_a_function_returning_an_optional_does_not_gain_any() {
    assert_eq!(
        fmt("bench 1\nrecord R{f:((int)->bool)?,g:(int)->bool?,h:((int)->bool fails)?}\n"),
        "bench 1\n\nrecord R { f: ((int) -> bool)?, g: (int) -> bool?, h: ((int) -> bool fails)? }\n"
    );
}

#[test]
fn an_optional_function_type_formats_to_itself_and_differs_from_its_look_alike() {
    let once = fmt("bench 1\nrecord R{f:( ( int )->bool )?,l:[((int)->int)?]}\n");
    assert_eq!(fmt(&once), once);
    let src_a = "bench 1\nrecord R { f: ((int) -> bool)? }\n";
    let src_b = "bench 1\nrecord R { f: (int) -> bool? }\n";
    assert_ne!(
        format!("{:?}", dump::dump(src_a, &parse(src_a))),
        format!("{:?}", dump::dump(src_b, &parse(src_b)))
    );
}

#[test]
fn parentheses_around_a_function_type_are_refused_unless_a_question_mark_follows() {
    for src in [
        "bench 1\nrecord R { f: ((int) -> bool) }\n",
        "bench 1\nrecord R { f: (int) }\n",
        "bench 1\nrecord R { f: ((int) -> bool)\n? }\n",
    ] {
        assert!(!parse(src).ok(), "{src:?} parses");
    }
    assert!(parse("bench 1\nrecord R { f: ((int) -> bool)? }\n").ok());
}

// ---- a `///` that follows a token is a plain comment; moved to a line of its own it would document ----

fn comment_lines(src: &str) -> Vec<String> {
    parse(src)
        .tokens
        .iter()
        .filter(|t| matches!(t.kind, TokenKind::Comment | TokenKind::DocComment))
        .map(|t| src[t.start..t.end].trim_end().to_string())
        .collect()
}

#[test]
fn a_demoted_triple_slash_comment_keeps_its_text_the_tree_and_a_fixed_point() {
    for src in [
        "bench 1\nfn f(g: (int /// cm\n) -> int fails, h: int) {}\n",
        "bench 1\nrecord S { radius: f64, t /// cm\n: f64? = none, stop: bool? }\n",
        "bench 1\npub /// cm\n builder B { a: int }\n",
        "bench 1\nfn /// cm\n f(a: int,  b: int,) {}\n",
        "bench 1\nfn f( /// cm\na: int, b: f64 = 1.5) -> [it] { return [] }\n",
        "bench 1\nfn f() {\nlet x = [ /// cm\n\"a\": 1, \"b\": 2]//\n}\n",
        "bench 1\nfn f() {\nlet x = Set( /// cm\n[1, 2])\n}\n",
    ] {
        let out = format(src).unwrap_or_else(|d| panic!("{src:?} refused: {d:?}"));
        assert_eq!(
            format(&out).as_deref(),
            Ok(out.as_str()),
            "not a fixed point: {src:?}\n{out}"
        );
        assert!(
            bench_syntax::format::same_tree(src, &out),
            "tree changed: {src:?}\n{out}"
        );
        assert_eq!(
            comment_lines(src),
            comment_lines(&out),
            "comments changed: {src:?}\n{out}"
        );
    }
}

#[test]
fn two_line_comments_for_one_line_end_keep_one_line_each() {
    let out = fmt("bench 1\nfn f() {\nlet x = [ // a\n1]// b\n}\n");
    assert_eq!(comment_lines(&out), ["// a", "// b"], "{out}");
    assert_eq!(fmt(&out), out);
}

// A chain finds its own tokens by position, never by walking the file from its start: four times
// the chains take about four times as long, not sixteen (review of f9889691).
#[test]
fn timed_a_file_of_many_chains_formats_in_linear_time() {
    let time = |n: usize| {
        let mut src = String::from("bench 1\n\n");
        for i in 0..n {
            src.push_str(&format!("let p{i} = Face().a(1).b(2).c(3)\n"));
        }
        let t = std::time::Instant::now();
        let out = fmt(&src);
        assert!(out.ends_with(&format!("let p{} = Face().a(1).b(2).c(3)\n", n - 1)));
        t.elapsed().as_secs_f64()
    };
    let small = time(8_000);
    let large = time(32_000);
    assert!(
        large < small * 9.0 + 0.2,
        "8,000 chains took {small:.2}s, 32,000 took {large:.2}s: quadratic"
    );
}
