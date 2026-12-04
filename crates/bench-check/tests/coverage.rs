//! Rule coverage: every rule id in LANGUAGE.md is either tested here with a passing and a
//! refusing case (`ok!` and `bad!`, named by the id) or listed below with the phase that owns it.

use std::collections::BTreeMap;

const LANGUAGE: &str = include_str!("../../../kit/bench/LANGUAGE.md");
const TEST_FILES: &[(&str, &str)] = &[
    ("names.rs", include_str!("names.rs")),
    ("quarry.rs", include_str!("quarry.rs")),
    ("numbers.rs", include_str!("numbers.rs")),
    ("values.rs", include_str!("values.rs")),
    ("calls.rs", include_str!("calls.rs")),
    ("rulings.rs", include_str!("rulings.rs")),
    ("review_probes.rs", include_str!("review_probes.rs")),
];

/// Rules this crate does not test, by owner: the parser (bench-syntax's tests), the flow pass
/// (check-flow), the interpreter (bench-eval), or no rule at all (a table, a list, advice).
const EXEMPT: &[(&str, &str)] = &[
    // The preamble's example of an id, and tables that only index other rules.
    ("area.name", "an example id in the preamble"),
    (
        "types.table",
        "a table: every row is tested through the rules that use it",
    ),
    ("js.table", "a table of advice"),
    ("none.list", "a list of what the language lacks"),
    (
        "guarantee.runs",
        "the promise the whole checker serves; interpreter tests hold the run side",
    ),
    ("guarantee.placeholders", "documentation convention"),
    // Parser (bench-syntax): lexing, layout, grammar.
    ("lines.edition", "parser: E005"),
    ("lines.statements", "parser"),
    ("lines.trailing-commas", "parser"),
    ("lines.comments", "parser"),
    ("lines.keyword-fields", "parser"),
    ("settle.lex-brackets", "parser"),
    ("settle.lex-continuation", "parser"),
    ("settle.lex-arms", "parser"),
    ("settle.lex-misc", "parser"),
    ("decide.too-big", "parser: E021 depth cap (leaf ov4De3)"),
    ("settle.parse-forms", "parser"),
    ("settle.parser-choices", "parser"),
    (
        "settle.keywords",
        "parser refuses reserved words; this crate refuses redeclaring a built-in type name (tested as settle.keywords)",
    ),
    ("loop.no-bare-range", "parser: E014"),
    ("absent.no-if-let", "parser: E007, with the narrowing form as its tip"),
    ("fail.no-throw", "parser: E007, with `fail(...)` as its tip"),
    (
        "decide.precedence",
        "parser: E009 to E011; the operator table is the parser's",
    ),
    ("gen.functions-only", "parser: a generic record or alias does not parse"),
    (
        "decide.function-type-unit",
        "parser parses `()`; this crate resolves it (tested through fail.function-types and the lambda tests)",
    ),
    // Flow (check-flow): narrowing, definite assignment, all-paths-return, inout rules, must-mark.
    (
        "absent.narrowing",
        "check-flow; this crate lists the narrowable uses (tests/values.rs narrowing_hook_lists_the_uses)",
    ),
    ("absent.returning-block", "check-flow"),
    ("settle.narrowing-ends", "check-flow"),
    ("decide.narrowing-forms", "check-flow"),
    ("settle.definite", "check-flow; `late_init` marks the lets it checks"),
    ("fail.must-mark", "check-flow; calls carry `fails`"),
    ("inout.one-place", "check-flow"),
    ("inout.lifetime", "check-flow"),
    ("inout.pass-on", "check-flow"),
    ("inout.in-place", "bench-eval"),
    ("inout.read-vs-change", "advice"),
    ("decide.inout-places", "check-flow"),
    (
        "decide.capture",
        "check-flow reads the lambda's capture list (tested: lambda_tree_lists_captures); copy semantics are bench-eval's",
    ),
    // Interpreter (bench-eval): values and run-time behavior.
    ("values.copy", "bench-eval"),
    ("values.share-by-id", "bench-eval"),
    ("lines.eval-order", "bench-eval"),
    ("num.math-bits", "bench-eval"),
    ("num.pow", "bench-eval"),
    ("num.minmax", "bench-eval"),
    ("decide.sort", "bench-eval"),
    ("decide.math", "bench-eval"),
    ("decide.equality-keys", "bench-eval"),
    ("decide.counts", "bench-eval"),
    ("decide.string-edges", "bench-eval"),
    ("decide.whitespace", "bench-eval"),
    ("decide.assign-order", "bench-eval"),
    ("decide.entry-points", "the interpreter's API, not the language's"),
    ("settle.int-edges", "bench-eval"),
    ("settle.float-edges", "bench-eval"),
    ("settle.vec-edges", "bench-eval"),
    ("settle.print-word", "a definition"),
    ("settle.short-circuit", "bench-eval"),
    (
        "settle.collections",
        "bench-eval (tested here only as the typing of the changing functions)",
    ),
    ("settle.for", "bench-eval"),
    ("vec.order", "bench-eval"),
    ("fail.undoes-nothing", "bench-eval"),
    ("fail.prefer-optional", "advice"),
    (
        "fail.data",
        "typing tested through fail.match; the data is an ordinary record or union",
    ),
    ("str.escapes", "parser: E003 for a bad escape"),
    (
        "settle.branch-values",
        "parser: a block arm and an `if` expression with no `else` do not parse",
    ),
    ("gen.monomorphic", "lowering and bench-eval: a copy per type"),
    (
        "decide.discard",
        "the refusal (an unmarked failing call) is fail.must-mark, check-flow's",
    ),
];

const STR_FNS: &[&str] = &[
    "trim",
    "trimStart",
    "trimEnd",
    "split",
    "words",
    "splitBefore",
    "startsWith",
    "endsWith",
    "contains",
    "replace",
    "slice",
    "indexOf",
    "repeat",
    "String",
];
const LIST_FNS: &[&str] = &[
    "count",
    "map",
    "filter",
    "flatMap",
    "reduce",
    "any",
    "all",
    "contains",
    "find",
    "findIndex",
    "indexOf",
    "slice",
    "startsWith",
    "lastIndexOf",
    "reversed",
    "min",
    "max",
    "sorted",
    "join",
    "indexed",
    "List",
];

fn rule_ids() -> Vec<String> {
    let mut ids: Vec<String> = Vec::new();
    let mut rest = LANGUAGE;
    while let Some(i) = rest.find("**[") {
        rest = &rest[i + 3..];
        let Some(j) = rest.find("]**") else { break };
        let id = &rest[..j];
        if !id.is_empty()
            && id
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '.' || c == '-')
            && !ids.contains(&id.to_string())
        {
            ids.push(id.to_string());
        }
    }
    ids
}

/// Rule ids named by `ok!` and by `bad!` invocations (rustfmt may spread one over many lines,
/// so the text is scanned, not the lines).
fn tested() -> (BTreeMap<String, usize>, BTreeMap<String, usize>) {
    let (mut oks, mut bads) = (BTreeMap::new(), BTreeMap::new());
    for (_, text) in TEST_FILES {
        for (mac, is_ok) in [
            ("ok!(", true),
            ("bad!(", false),
            ("ok_files!(", true),
            ("bad_files!(", false),
        ] {
            let mut rest: &str = text;
            while let Some(i) = rest.find(mac) {
                let at_line_start = i == 0 || rest[..i].ends_with('\n');
                rest = &rest[i + mac.len()..];
                if !at_line_start {
                    continue;
                }
                let id = rest
                    .split(',')
                    .nth(1)
                    .map(|s| s.trim().trim_matches('"').to_string())
                    .unwrap_or_default();
                let map = if is_ok { &mut oks } else { &mut bads };
                *map.entry(id).or_insert(0) += 1;
            }
        }
    }
    (oks, bads)
}

#[test]
fn every_typing_rule_has_a_passing_and_a_refusing_test() {
    let (oks, bads) = tested();
    let mut ids = rule_ids();
    for f in STR_FNS {
        ids.push(format!("str.fn.{f}"));
    }
    for f in LIST_FNS {
        ids.push(format!("list.fn.{f}"));
    }
    ids.retain(|i| i != "str.fn" && i != "list.fn");
    let mut missing = Vec::new();
    let mut covered = 0;
    let mut exempt = 0;
    for id in &ids {
        if EXEMPT.iter().any(|(e, _)| e == id) {
            exempt += 1;
            continue;
        }
        let (o, b) = (oks.get(id).copied().unwrap_or(0), bads.get(id).copied().unwrap_or(0));
        if o == 0 || b == 0 {
            missing.push(format!("{id} (ok {o}, bad {b})"));
        } else {
            covered += 1;
        }
    }
    assert!(
        missing.is_empty(),
        "rules without both a passing and a refusing test: {missing:?}"
    );
    eprintln!(
        "rules: {} total, {covered} tested with ok and bad, {exempt} owned by another phase",
        ids.len()
    );
}

#[test]
fn exemptions_name_real_rules_and_tests_name_real_rules() {
    let mut ids = rule_ids();
    for f in STR_FNS {
        ids.push(format!("str.fn.{f}"));
    }
    for f in LIST_FNS {
        ids.push(format!("list.fn.{f}"));
    }
    for (e, _) in EXEMPT {
        assert!(ids.contains(&e.to_string()), "exempt id {e} is not in LANGUAGE.md");
    }
    let (oks, bads) = tested();
    for id in oks.keys().chain(bads.keys()) {
        assert!(
            ids.contains(id),
            "a test cites `{id}`, which is not a rule id in LANGUAGE.md"
        );
    }
}

#[test]
fn the_spec_has_the_ids_this_test_expects() {
    assert!(rule_ids().len() >= 170, "{} ids", rule_ids().len());
}
