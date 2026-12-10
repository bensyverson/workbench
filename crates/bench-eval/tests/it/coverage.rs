//! Rule coverage: every rule of LANGUAGE.md that has a run-time side is named by at least one
//! test here (`rt!(name, "rule.id", ...)` or `let _rule = "rule.id"`). A rule that is only
//! parsed or checked belongs to `bench-syntax`'s and `bench-check`'s coverage tests.

const LANGUAGE: &str = include_str!("../../../../bench/LANGUAGE.md");
const TEST_FILES: &[&str] = &[
    include_str!("numbers.rs"),
    include_str!("strings.rs"),
    include_str!("lists.rs"),
    include_str!("flow.rs"),
    include_str!("budget.rs"),
    include_str!("budgets.rs"),
    include_str!("review47_probes.rs"),
    include_str!("vectors_f32.rs"),
];

/// The rules the interpreter must have a test for. The first block is the ids `bench-check`
/// exempts as "bench-eval"; the rest are rules with a run-time side that the checker tests only
/// by refusal.
const RUNTIME: &[&str] = &[
    "values.copy",
    "values.share-by-id",
    "lines.eval-order",
    "num.math-bits",
    "num.pow",
    "num.minmax",
    "decide.sort",
    "decide.math",
    "decide.equality-keys",
    "decide.counts",
    "decide.string-edges",
    "decide.whitespace",
    "decide.assign-order",
    "decide.map-default-lazy",
    "settle.int-edges",
    "settle.float-edges",
    "settle.vec-edges",
    "settle.short-circuit",
    "settle.collections",
    "settle.for",
    "vec.order",
    "fail.undoes-nothing",
    "inout.in-place",
    "gen.monomorphic",
    "decide.capture",
    "decide.changing-call-reads",
    // Run-time sides of rules the checker tests by refusal.
    "guarantee.runs",
    "lines.constants",
    "lines.decl-order",
    "values.recursive-types",
    "num.convert",
    "num.compare-types",
    "num.operators",
    "num.div-rem-pow",
    "num.wrap-sat-bits",
    "num.ieee",
    "num.math-fns",
    "num.abs-min-max-int",
    "num.round",
    "num.parse",
    "call.ufcs",
    "call.args",
    "inout.pass-on",
    "inout.read-vs-change",
    "str.fixed",
    "str.shortest",
    "str.commas",
    "str.hex",
    "str.any-expr",
    "str.escapes",
    "str.compare-join",
    "str.order",
    "str.char",
    "str.views",
    "str.fn.trim",
    "str.fn.split",
    "str.fn.words",
    "str.fn.splitBefore",
    "str.fn.startsWith",
    "str.fn.replace",
    "str.fn.slice",
    "str.fn.indexOf",
    "str.fn.repeat",
    "str.fn.String",
    "absent.chain-fallback",
    "absent.unwrap",
    "absent.narrowing",
    "fail.fail",
    "fail.try",
    "fail.data",
    "fail.match",
    "fail.function-types",
    "rec.record",
    "rec.equality",
    "rec.enum",
    "rec.pattern-binding",
    "rec.match-cover",
    "rec.match-expression",
    "rec.match-assign",
    "rec.match-ends-function",
    "rec.tuple",
    "list.type",
    "list.empty-literal",
    "list.change",
    "list.index",
    "list.fn.map",
    "list.fn.find",
    "list.fn.indexOf",
    "list.fn.slice",
    "list.fn.startsWith",
    "list.fn.reversed",
    "list.fn.min",
    "list.fn.List",
    "map.read-write",
    "map.default",
    "set.type",
    "vec.basics",
    "decide.vectors-f32",
    "decide.inout-copies",
    "var.let-var",
    "fn.if",
    "fn.recursion",
    "loop.forms",
    "loop.range",
    "decide.shift",
    "decide.neg-exponent",
    "decide.capacity",
    "decide.conversions",
    "settle.compare-example",
    "decide.interpolation-types",
    "decide.core-builtins",
    "decide.failing-lambdas",
    "decide.optional-chain",
    "decide.defaults",
    "decide.vectors",
    "decide.budgets",
    "decide.trap-names",
    "decide.int-pow",
];

fn ids_in_language() -> Vec<String> {
    let mut out = Vec::new();
    for line in LANGUAGE.lines() {
        let mut rest = line;
        while let Some(i) = rest.find("**[") {
            let after = &rest[i + 3..];
            if let Some(j) = after.find("]**") {
                out.push(after[..j].to_string());
                rest = &after[j..];
            } else {
                break;
            }
        }
    }
    out
}

fn ids_tested() -> Vec<String> {
    let mut out = Vec::new();
    for text in TEST_FILES {
        for marker in ["\nrt!(", "\n    let _rule = "] {
            let mut rest: &str = text;
            while let Some(i) = rest.find(marker) {
                let after = &rest[i + marker.len()..];
                if let Some(q) = after.find('"') {
                    // For `rt!`, the id is the first string after the test's name.
                    let lit = &after[q + 1..];
                    if let Some(e) = lit.find('"') {
                        out.push(lit[..e].to_string());
                    }
                }
                rest = after;
            }
        }
    }
    out
}

#[test]
fn every_run_time_rule_has_a_test() {
    let tested = ids_tested();
    let missing: Vec<&&str> = RUNTIME.iter().filter(|id| !tested.iter().any(|t| t == **id)).collect();
    assert!(missing.is_empty(), "run-time rules with no test: {missing:?}");
}

#[test]
fn every_id_named_exists_in_the_language() {
    let known = ids_in_language();
    let has = |id: &str| known.iter().any(|k| k == id) || id.starts_with("str.fn.") || id.starts_with("list.fn.");
    let bad: Vec<String> = ids_tested()
        .into_iter()
        .chain(RUNTIME.iter().map(|s| s.to_string()))
        .filter(|id| !has(id))
        .collect();
    assert!(bad.is_empty(), "ids that LANGUAGE.md does not define: {bad:?}");
}
