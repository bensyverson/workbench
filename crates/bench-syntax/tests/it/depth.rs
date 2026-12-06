//! [decide.too-big]: a file's tree is never more than 150 levels deep, and every link of a chain
//! the parser builds in a loop counts toward that.

use crate::common;

use bench_syntax::parse;
use common::{big_stack, dump::dump, goldens, mutate};
use wb_base::Value;

const MAX_TREE_DEPTH: usize = 150;

/// The number of nodes (objects with a string `type`) on the longest path below `v`.
fn levels(v: &Value) -> usize {
    match v {
        Value::Array(items) => items.iter().map(levels).max().unwrap_or(0),
        Value::Object(m) => {
            let below = m.values().map(levels).max().unwrap_or(0);
            usize::from(matches!(m.get("type"), Some(Value::String(_)))) + below
        }
        _ => 0,
    }
}

/// Edges from the `File` node to the deepest node: a file with one declaration holding one leaf is 2.
fn tree_depth(src: &str) -> usize {
    levels(&dump(src, &parse(src))) - 1
}

fn too_big(src: &str) -> bool {
    parse(src).diagnostics.iter().any(|d| d.code == "E021")
}

fn assert_in_bounds(src: &str) {
    let d = tree_depth(src);
    assert!(
        d <= MAX_TREE_DEPTH,
        "depth {d} for {:?}",
        src.chars().take(80).collect::<String>()
    );
}

fn let_of(expr: &str) -> String {
    format!("bench 1\nlet X: int = {expr}\n")
}

fn in_fn(body: &str) -> String {
    format!("bench 1\nfn f() {{\n{body}\n}}\n")
}

fn sum(terms: usize) -> String {
    let_of(&vec!["1"; terms].join(" + "))
}

fn posts(links: usize, link: &str) -> String {
    let_of(&format!("a{}", link.repeat(links)))
}

fn coalesce(terms: usize) -> String {
    let_of(&vec!["a"; terms].join(" ?? "))
}

#[test]
fn a_sum_of_149_terms_fits_and_150_is_too_big() {
    big_stack(|| {
        assert!(!too_big(&sum(149)));
        assert_eq!(tree_depth(&sum(149)), 150);
        assert!(too_big(&sum(150)));
        assert!(too_big(&sum(151)));
        assert!(too_big(&sum(5000)));
    });
}

#[test]
fn the_refusal_is_at_the_expression_with_the_tip() {
    let src = sum(300);
    let p = parse(&src);
    let d = p.diagnostics.iter().find(|d| d.code == "E021").expect("E021");
    assert_eq!(d.tip, "Break this into smaller pieces with `let`.");
    assert!(src[d.range.start..d.range.end].starts_with("1 + 1 + 1"));
    assert!(d.range.end - d.range.start > 100);
}

#[test]
fn a_long_postfix_chain_is_refused() {
    big_stack(|| {
        for link in [".b", "?.b", "()", "[0]"] {
            assert!(!too_big(&posts(20, link)), "{link}");
            assert!(!too_big(&posts(148, link)), "{link}");
            assert!(too_big(&posts(149, link)), "{link}");
            assert!(too_big(&posts(400, link)), "{link}");
        }
    });
}

#[test]
fn a_long_coalesce_chain_is_refused() {
    big_stack(|| {
        assert!(!too_big(&coalesce(20)));
        assert!(too_big(&coalesce(151)));
        assert!(too_big(&coalesce(2000)));
    });
}

#[test]
fn a_long_run_of_question_marks_and_a_long_else_if_chain_are_refused() {
    big_stack(|| {
        let opt = |n: usize, q: &str| format!("bench 1\nlet X: int{} = 1\n", q.repeat(n));
        let else_if = |n: usize| in_fn(&format!("if a {{ 1 }}{}", " else if a { 1 }".repeat(n)));
        let else_if_expr = |n: usize| {
            in_fn(&format!(
                "let x = if a {{ 1 }}{} else {{ 2 }}",
                " else if a { 1 }".repeat(n)
            ))
        };
        for q in ["?", "??"] {
            assert!(!too_big(&opt(20, q)), "{q}");
            assert!(too_big(&opt(3000, q)), "{q}");
        }
        assert!(!too_big(&opt(148, "?")));
        assert_eq!(tree_depth(&opt(148, "?")), 150);
        assert!(too_big(&opt(149, "?")));
        assert!(!too_big(&opt(74, "??")));
        assert!(too_big(&opt(75, "??")));
        for make in [&else_if as &dyn Fn(usize) -> String, &else_if_expr] {
            assert!(!too_big(&make(60)));
            assert!(tree_depth(&make(60)) <= MAX_TREE_DEPTH);
            assert!(!too_big(&make(120)));
            assert!(too_big(&make(160)));
            assert!(too_big(&make(3000)));
        }
        for n in [140, 143, 144, 145, 146, 147, 148, 150, 152, 400] {
            for src in [opt(n, "?"), opt(n, "??"), else_if(n), else_if_expr(n)] {
                if !too_big(&src) {
                    assert_in_bounds(&src);
                }
            }
        }
    });
}

#[test]
fn chains_under_and_inside_each_other_add_up() {
    big_stack(|| {
        let half = 80;
        // A postfix chain is the left end of a sum: the sum's links sit above all of it.
        let left = let_of(&format!("a{}{}", ".b".repeat(half), " + 1".repeat(half)));
        assert!(too_big(&left));
        // A chain in an argument, in a chain that is itself a link.
        let args = let_of(&format!(
            "f({}){}",
            sum(half).replace("bench 1\nlet X: int = ", ""),
            ".b".repeat(half)
        ));
        assert!(too_big(&args));
        // A chain in parentheses at the left end.
        let paren = let_of(&format!("({}){}", vec!["1"; half].join(" + "), ".b".repeat(half)));
        assert!(too_big(&paren));
        // A block inside a chain's operand.
        let lambda = let_of(&format!("((a) => {{ return a }}){}", ".b".repeat(100)));
        assert!(!too_big(&lambda));
    });
}

#[test]
fn chains_that_fit_stay_in_bounds() {
    big_stack(|| {
        for src in [sum(100), posts(100, ".b"), posts(60, "()"), coalesce(100)] {
            assert!(!too_big(&src));
            assert_in_bounds(&src);
        }
    });
}

/// Chains inside other constructs, grown one link at a time: whatever is not refused is in bounds,
/// and the cap does fire.
#[test]
fn chains_in_other_constructs_stop_at_the_cap() {
    big_stack(|| {
        let b = |k: usize| ".b".repeat(k);
        let ix = |k: usize| "[0]".repeat(k);
        let plus = |k: usize| " + 1".repeat(k);
        let templates: Vec<Box<dyn Fn(usize) -> String>> = vec![
            Box::new(move |k| {
                format!(
                    "(a) => {{ return ((x) => a[f(a){}]{}{})(a) }}",
                    b(k / 3),
                    ix(k / 3),
                    plus(k / 3)
                )
            }),
            Box::new(move |k| format!("((x) => a{})(a){}", b(k / 2), plus(k / 2))),
            Box::new(move |k| format!("-f(-f(a{}){})", b(k / 2), b(k / 2))),
            Box::new(move |k| format!("f(a[a{}]{}){}", b(k / 3), ix(k / 3), plus(k / 3))),
            Box::new(move |k| format!("f(\"{{a{}}}\"){}", b(k / 2), plus(k / 2))),
            Box::new(move |k| format!("1{}", " + f(a)".repeat(k))),
            Box::new(move |k| format!("f(a{}){}", b(k / 2), "(a)".repeat(k / 2))),
            Box::new(move |k| format!("(a) => {{ return a{} }}{}", b(k / 2), plus(k / 2))),
            Box::new(move |k| format!("a[a{} ?? a]{}", b(k / 3), ix(k / 3))),
        ];
        for (i, template) in templates.iter().enumerate() {
            let mut fired = false;
            for k in 0..320 {
                let src = in_fn(&format!("let x = {}", template(k)));
                if too_big(&src) {
                    fired = true;
                } else {
                    assert!(tree_depth(&src) <= MAX_TREE_DEPTH, "template {i}, k = {k}");
                }
            }
            assert!(fired, "template {i} never reached the cap");
        }
    });
}

/// Every shape of nesting, at sizes around the cap.
fn shapes(n: usize) -> Vec<String> {
    let nest = |open: &str, close: &str| let_of(&format!("{}1{}", open.repeat(n), close.repeat(n)));
    let fnest = |open: &str, close: &str| in_fn(&format!("let x = {}1{}", open.repeat(n), close.repeat(n)));
    vec![
        sum(n),
        posts(n, ".b"),
        posts(n, "[0]"),
        posts(n, "()"),
        coalesce(n),
        nest("(", ")"),
        nest("[", "]"),
        nest("-", ""),
        nest("!", ""),
        nest("try ", ""),
        nest("a ** ", ""),
        fnest("f(", ")"),
        fnest("(a) => ", ""),
        fnest("(a) => { return ", " }"),
        fnest("if a { ", " } else { 1 }"),
        fnest("match a { .b => ", " }"),
        fnest("[1: ", "]"),
        fnest("\"{", "}\""),
        in_fn(&format!("{}{}", "if a {\n".repeat(n), "}".repeat(n))),
        in_fn(&format!("{}{}", "while a {\n".repeat(n), "}".repeat(n))),
        in_fn(&format!("{}{}", "for i in 0 ..< 1 {\n".repeat(n), "}".repeat(n))),
        in_fn(&format!("{}{}", "match a {\n.b => {\n".repeat(n), "}}".repeat(n))),
        in_fn(&format!("let x = {}", "a.b + ".repeat(n))),
        in_fn(&format!(
            "let x = (a) => {{ return {}1\n}}",
            "a.b.c(1).d + ".repeat(n / 2)
        )),
        format!("bench 1\nlet X: {}int{}\n", "[".repeat(n), "]".repeat(n)),
        format!("bench 1\nlet X: {}int\n", "(int, ".repeat(n)),
    ]
}

/// A small deterministic generator: nesting and chains mixed at random.
struct Rng(u64);

impl Rng {
    fn below(&mut self, n: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 33) % n
    }
}

fn random_expr(r: &mut Rng, budget: u32) -> String {
    if budget == 0 {
        return "a".into();
    }
    let b = budget - 1;
    let reps = r.below(70) as usize;
    match r.below(12) {
        0 => format!("({})", random_expr(r, b)),
        1 => format!("f({}){}", random_expr(r, b), ".b".repeat(reps)),
        2 => format!("a[{}]{}", random_expr(r, b), "[0]".repeat(reps)),
        3 => format!("[{}]", random_expr(r, b)),
        4 => format!("{}{}", random_expr(r, b), " + 1".repeat(reps)),
        5 => format!("{}{}", random_expr(r, b), " ?? a".repeat(reps)),
        6 => format!("((x) => {})({})", random_expr(r, b), random_expr(r, b)),
        7 => format!("if c {{ {} }} else {{ {} }}", random_expr(r, b), random_expr(r, b)),
        8 => format!("-{}", random_expr(r, b)),
        9 => format!("(a) => {{ return {} }}", random_expr(r, b)),
        10 => format!("a{}.g({})", ".b".repeat(reps), random_expr(r, b)),
        _ => format!("\"{{{}}}\"", random_expr(r, b)),
    }
}

#[test]
fn no_parsed_tree_is_deeper_than_the_cap() {
    big_stack(|| {
        let (corpus, strings, golden) = (goldens::corpus(), goldens::test_strings(), goldens::mutants());
        for file in &corpus {
            assert_in_bounds(&file.source);
        }
        for (source, _) in &strings {
            assert_in_bounds(source);
        }
        let pool = goldens::pool(&corpus, &strings);
        for src in mutate::mutants(&pool, golden.seed, golden.count) {
            assert_in_bounds(&src);
        }
        for n in [1, 2, 3, 50, 74, 75, 76, 100, 148, 149, 150, 151, 152, 400] {
            for src in shapes(n) {
                assert_in_bounds(&src);
            }
        }
        let mut r = Rng(0xbe9c);
        let mut refused = 0;
        for _ in 0..600 {
            let depth = 2 + r.below(14) as u32;
            let src = in_fn(&format!("let x = {}", random_expr(&mut r, depth)));
            assert_in_bounds(&src);
            refused += usize::from(too_big(&src));
        }
        assert!(refused > 50, "the random trees never reach the cap: {refused} refused");
    });
}
