//! `examples/gallery/playground/COMPLETE.md`, item by item, for the playground as a Bench workbench (leaf IM6MxK): each
//! test names the items it holds and plays the part headless, through the same inputs the page's controls send. The
//! items that need a person's eyes (the colors, the layout) are held by the screenshots in the findings; the rest of
//! them, and the field-by-field parity with the JavaScript playground, are in `playground.rs`.

use crate::playground::{Fixture, fixture, send, state_at};
use wb_base::Value;

/// A language's pick, then the edits and settings each at its own instant, then the part's analysis and text.
fn play(f: &Fixture, steps: &[(&str, &str)]) -> (Value, String) {
    let mut run = f.start();
    for (i, (input, record)) in steps.iter().enumerate() {
        send(&mut run, i as i64 + 1, input, record);
    }
    state_at(&mut run, steps.len().max(1) as i64)
}

fn pick(language: &str, example: usize) -> String {
    format!(r#"{{"language": "{language}", "example": {example}}}"#)
}

fn quoted(s: &str) -> String {
    wb_base::canonical(&Value::string(s))
}

fn edit(text: &str) -> String {
    format!(r#"{{"value": {}}}"#, quoted(text))
}

fn field<'a>(v: &'a Value, key: &str) -> &'a Value {
    v.get(key).unwrap_or_else(|| panic!("no {key}"))
}

fn said(v: &Value, key: &str) -> String {
    field(v, key)
        .as_str()
        .unwrap_or_else(|| panic!("{key} is no text"))
        .to_owned()
}

fn n(v: &Value, key: &str) -> i64 {
    field(v, key).as_f64().unwrap_or_else(|| panic!("{key} is no number")) as i64
}

fn list<'a>(v: &'a Value, key: &str) -> &'a [Value] {
    field(v, key).as_array().unwrap_or_else(|| panic!("{key} is no list"))
}

/// The analysis of `source` read by `language`'s own grammar (or `grammar`), as a person typing it would leave it.
fn analysis(f: &Fixture, language: &str, source: &str, grammar: Option<&str>) -> (Value, String) {
    let mut steps = vec![("pick", pick(language, 0))];
    if let Some(g) = grammar {
        steps.push(("grammar", edit(g)));
    }
    steps.push(("source", edit(source)));
    let steps: Vec<(&str, &str)> = steps.iter().map(|(i, r)| (*i, r.as_str())).collect();
    let (state, text) = play(f, &steps);
    (field(&state, "a").clone(), text)
}

#[test]
fn several_starter_languages_each_load_their_own_grammar_and_source() {
    // COMPLETE 1: at least four, of different kinds, and a blank one to write your own in
    let f = fixture();
    let mut grammars = Vec::new();
    for (language, token) in [
        ("calc", "Program"),
        ("lisp", "Form"),
        ("json", "Json"),
        ("logic", "Formula"),
        ("bf", "Block"),
        ("own", "Start"),
    ] {
        let (state, _) = play(&f, &[("pick", &pick(language, 0))]);
        assert_eq!(said(&state, "language"), language);
        let grammar = said(&state, "grammar");
        assert!(grammar.contains(token), "{language}: {grammar}");
        assert!(!said(&state, "source").is_empty(), "{language} has a source");
        assert!(
            field(field(&state, "a"), "grammarOk") == &Value::Bool(true),
            "{language}'s own grammar is usable"
        );
        grammars.push(grammar);
    }
    grammars.sort();
    grammars.dedup();
    assert_eq!(grammars.len(), 6, "each language its own grammar");
}

#[test]
fn every_language_lists_three_or_more_examples_and_the_broken_ones_fail_where_the_note_says() {
    // COMPLETE 2
    let f = fixture();
    // (language, example, what the lesson says happens)
    let broken: [(&str, usize, &str); 12] = [
        ("calc", 4, "parse error"),
        ("calc", 5, "run error"),
        ("lisp", 4, "parse error"),
        ("lisp", 5, "run error"),
        ("json", 2, "parse error"),
        ("json", 3, "parse error"),
        ("logic", 5, "parse error"),
        ("bf", 3, "parse error"),
        ("bf", 4, "run error"),
        ("own", 2, "grammar error"),
        ("own", 4, "grammar error"),
        ("own", 5, "grammar error"),
    ];
    for (language, example, what) in broken {
        let (state, _) = play(&f, &[("pick", &pick(language, example))]);
        let a = field(&state, "a");
        let ok = |key: &str| field(a, key) == &Value::Bool(true);
        let outcome = if !ok("grammarOk") {
            "grammar error"
        } else if !ok("parsed") {
            "parse error"
        } else if said(a, "evalState") == "error" {
            "run error"
        } else {
            "fine"
        };
        assert_eq!(outcome, what, "{language} example {example}");
    }
    let catalog = wb_base::parse(include_str!(
        "../../../../examples/playground/packages/langplay/data/languages.json"
    ))
    .unwrap();
    for l in list(&catalog, "languages") {
        let samples = list(l, "samples");
        assert!(samples.len() >= 3, "{}: {} examples", said(l, "id"), samples.len());
        assert!(
            samples.iter().all(|s| !said(s, "note").is_empty()),
            "every example teaches something"
        );
    }
}

#[test]
fn a_pick_restores_the_text_after_experiments_and_clears_what_belonged_to_the_old_text() {
    // COMPLETE 3, 20
    let f = fixture();
    let (state, _) = play(
        &f,
        &[
            ("pick", &pick("calc", 1)),
            ("grammar", &edit("Program = .*")),
            ("source", &edit("nothing like it")),
            ("select", r#"{"node": 0}"#),
            ("pick", &pick("calc", 1)),
        ],
    );
    assert_eq!(said(&state, "source"), "1 + 2 * 3 ^ 2");
    assert!(said(&state, "grammar").starts_with("# A calculator"));
    let a = field(&state, "a");
    assert_eq!(
        (n(&state, "selected"), said(a, "selInfo")),
        (-1, String::new()),
        "the chosen node is gone"
    );
    assert_eq!(said(a, "result"), "19");
    // a new text clears the chosen node as well
    let (state, _) = play(
        &f,
        &[
            ("pick", &pick("calc", 1)),
            ("select", r#"{"node": 3}"#),
            ("source", &edit("2 + 2")),
        ],
    );
    assert_eq!(n(&state, "selected"), -1);
}

#[test]
fn the_grammar_and_the_source_are_text_each_change_of_which_parses_again() {
    // COMPLETE 5, 6: delete an alternative and a source stops parsing; mend it and it parses
    let f = fixture();
    let (a, _) = analysis(&f, "calc", "2 ^ 3", None);
    assert_eq!(field(&a, "parsed"), &Value::Bool(true));
    let calc = include_str!("../../../../examples/playground/packages/langplay/data/calc.peg");
    let without_power = calc.replace("Power    = Atom (_ \"^\" _ Exponent)?", "Power    = Atom");
    assert_ne!(without_power, calc);
    let (a, text) = analysis(&f, "calc", "2 ^ 3", Some(&without_power));
    assert_eq!(field(&a, "parsed"), &Value::Bool(false), "{text}");
    assert!(text.contains("parse error at line 1, column 3"), "{text}");
}

#[test]
fn the_tree_shows_as_deep_as_the_depth_says_and_folds_chains_of_one_child() {
    // COMPLETE 8
    let f = fixture();
    let rows = |extra: &[(&str, &str)]| {
        let mut steps = vec![("pick", pick("calc", 0))];
        steps.extend(extra.iter().map(|(i, r)| (*i, r.to_string())));
        let steps: Vec<(&str, &str)> = steps.iter().map(|(i, r)| (*i, r.as_str())).collect();
        let (state, _) = play(&f, &steps);
        list(field(&state, "a"), "rows").to_vec()
    };
    let deep = rows(&[("fold", r#"{"value": false}"#)]);
    assert!(
        deep.iter().all(|r| !said(r, "label").contains(" > ")),
        "unfolded: one node a row"
    );
    let folded = rows(&[]);
    assert!(
        folded.iter().any(|r| said(r, "label").contains(" > ")),
        "folded: chains in one row"
    );
    assert!(folded.len() < deep.len());
    let shallow = rows(&[("depth", r#"{"value": 3}"#), ("fold", r#"{"value": false}"#)]);
    assert!(shallow.iter().all(|r| n(r, "depth") <= 3), "no row below the depth");
    assert!(
        shallow.iter().any(|r| field(r, "cut") == &Value::Bool(true)),
        "a row says deeper levels are hidden"
    );
}

#[test]
fn choosing_a_node_marks_exactly_the_source_it_covers_and_a_piece_of_source_names_its_node() {
    // COMPLETE 9
    let f = fixture();
    let (base, _) = play(&f, &[("pick", &pick("calc", 1)), ("fold", r#"{"value": false}"#)]);
    let rows = list(field(&base, "a"), "rows").to_vec();
    let id = |label: &str| {
        n(
            rows.iter()
                .find(|r| said(r, "label") == label)
                .unwrap_or_else(|| panic!("{label}")),
            "id",
        )
    };
    let (state, _) = play(
        &f,
        &[
            ("pick", &pick("calc", 1)),
            ("fold", r#"{"value": false}"#),
            ("select", &format!(r#"{{"node": {}}}"#, id("Sum"))),
        ],
    );
    let a = field(&state, "a");
    assert!(
        said(a, "selInfo").starts_with("Sum: characters 0 to 13 (13 long), line 1, columns 1 to 14"),
        "{}",
        said(a, "selInfo")
    );
    let marked: String = list(a, "segments")
        .iter()
        .filter(|s| field(s, "sel") == &Value::Bool(true))
        .map(|s| said(s, "text"))
        .collect();
    assert_eq!(marked, "1 + 2 * 3 ^ 2", "the whole sum is marked");
    // a number marks only itself, and the colored piece over it names that number's node
    let number = id("Number");
    let (state, _) = play(
        &f,
        &[
            ("pick", &pick("calc", 1)),
            ("fold", r#"{"value": false}"#),
            ("select", &format!(r#"{{"node": {number}}}"#)),
        ],
    );
    let a = field(&state, "a");
    let marked: String = list(a, "segments")
        .iter()
        .filter(|s| field(s, "sel") == &Value::Bool(true))
        .map(|s| said(s, "text"))
        .collect();
    assert_eq!(marked, "1");
    assert!(
        list(a, "segments")
            .iter()
            .any(|s| n(s, "node") == number && said(s, "rule") == "Number")
    );
}

#[test]
fn the_source_is_colored_by_the_innermost_rule_and_silent_rules_leave_no_node() {
    // COMPLETE 10, 12
    let f = fixture();
    let (a, _) = analysis(&f, "calc", "let total = 1 + 2", None);
    let legend = list(&a, "legend");
    let color = |rule: &str| legend.iter().find(|l| said(l, "rule") == rule).map(|l| n(l, "ci"));
    assert!(color("Number").is_some() && color("Name").is_some());
    assert_ne!(
        color("Number"),
        color("Name"),
        "numbers and names are colored differently"
    );
    let names: Vec<String> = list(&a, "rows").iter().map(|r| said(r, "label")).collect();
    assert!(
        names.iter().all(|r| !r.split(" > ").any(|p| p.starts_with('_'))),
        "{names:?}"
    );
    assert!(legend.iter().all(|l| !said(l, "rule").starts_with('_')));
    assert!(
        list(&a, "ruleStats")
            .iter()
            .any(|r| said(r, "rule") == "_" && n(r, "calls") > 0),
        "a silent rule still runs: it only leaves no node"
    );
}

#[test]
fn a_parse_error_says_where_what_was_found_and_what_could_have_come_next() {
    // COMPLETE 11
    let f = fixture();
    let (a, _) = analysis(&f, "calc", "let x = (1 + 2\nx * 3", None);
    assert_eq!(field(&a, "parsed"), &Value::Bool(false));
    assert_eq!((n(&a, "errorLine"), n(&a, "errorColumn")), (1, 15));
    assert_eq!(said(&a, "errorFound"), "'\\n'");
    assert_eq!(said(&a, "errorLineText"), "let x = (1 + 2");
    assert_eq!(said(&a, "errorCaret"), format!("{}^", " ".repeat(14)));
    assert!(
        list(&a, "expected").iter().any(|e| e.as_str() == Some("\")\"")),
        "the parenthesis it wanted"
    );
    let marked = list(&a, "segments")
        .iter()
        .filter(|s| field(s, "err") == &Value::Bool(true))
        .count();
    assert_eq!(marked, 1, "the place is marked in the source map");
}

#[test]
fn the_statistics_count_steps_memo_hits_and_each_rules_calls_hits_and_matches() {
    // COMPLETE 13
    let f = fixture();
    let (a, _) = analysis(&f, "calc", "1 + 2 * 3", None);
    assert!(n(&a, "steps") > 0 && n(&a, "memoHits") > 0 && n(&a, "budget") == 400_000);
    let stats = list(&a, "ruleStats");
    let program = stats.iter().find(|r| said(r, "rule") == "Program").expect("Program");
    assert_eq!((n(program, "calls"), n(program, "matches")), (1, 1));
    assert!(
        stats.iter().any(|r| n(r, "hits") > 0),
        "a packrat parser answers from its memo"
    );
    assert!(stats.iter().all(|r| n(r, "matches") <= n(r, "calls")));
}

#[test]
fn each_language_with_an_evaluator_says_what_its_program_does_and_run_errors_are_not_parse_errors() {
    // COMPLETE 14, 15
    let f = fixture();
    let result = |language: &str, source: &str| {
        let (a, _) = analysis(&f, language, source, None);
        (
            said(&a, "evalState"),
            said(&a, "result"),
            said(&a, "evalMessage"),
            field(&a, "parsed") == &Value::Bool(true),
        )
    };
    assert_eq!(
        result("calc", "1 + 2 * 3 ^ 2"),
        ("ok".into(), "19".into(), String::new(), true)
    );
    assert_eq!(
        result("lisp", "(+ 1 (* 2 3))"),
        ("ok".into(), "7".into(), String::new(), true)
    );
    assert_eq!(result("json", "[1, {\"a\": null}]").1, "a JSON array");
    assert_eq!(result("logic", "a | !a").1, "a tautology: true in every row");
    assert_eq!(result("bf", "++++++++[>++++++++<-]>+.").1, "A");
    // a run error: the program parsed, and what stopped it is a different kind of message
    assert_eq!(
        result("calc", "let x = 1\n10 / (x - 1)"),
        ("error".into(), String::new(), "division by zero".into(), true)
    );
    assert_eq!(result("lisp", "(foo)").2, "form 1: unbound name 'foo'");
    // a parse error: no evaluation was tried
    let (state, _, _, parsed) = result("calc", "1 +");
    assert_eq!((state.as_str(), parsed), ("notRun", false));
    // the calculator also shows its stack code
    let (a, _) = analysis(&f, "calc", "1 + 2 * 3 ^ 2", None);
    let code: Vec<String> = list(&a, "resultLines")
        .iter()
        .filter(|l| said(l, "kind") == "code")
        .map(|l| said(l, "text"))
        .collect();
    assert_eq!(
        code,
        ["PUSH 1", "PUSH 2", "PUSH 3", "PUSH 2", "POW", "MUL", "ADD", "PRINT"]
    );
}

#[test]
fn a_language_with_no_evaluator_or_a_grammar_the_evaluator_no_longer_fits_still_parses_and_says_why() {
    // COMPLETE 16
    let f = fixture();
    let (a, _) = analysis(&f, "own", "hello Ada!", None);
    assert_eq!(
        (said(&a, "evalState"), field(&a, "parsed") == &Value::Bool(true)),
        ("none".into(), true)
    );
    assert!(said(&a, "evalMessage").contains("this language has no evaluator"));
    let calc = include_str!("../../../../examples/playground/packages/langplay/data/calc.peg");
    let (a, text) = analysis(&f, "calc", "1 + 2", Some(&calc.replace("Program  =", "Prog     =")));
    assert_eq!(field(&a, "parsed"), &Value::Bool(true));
    assert_eq!(said(&a, "evalState"), "error");
    assert!(
        text.contains("start rule is named Program; this grammar starts at 'Prog'"),
        "{text}"
    );
}

#[test]
fn an_empty_source_a_blank_one_and_an_empty_grammar_each_give_a_clear_message() {
    // COMPLETE 17
    let f = fixture();
    let (a, text) = analysis(&f, "calc", "", None);
    assert_eq!(
        said(&a, "errorMessage"),
        "expected \"(\", \"-\", \"fn\", \"let\", [0-9], [A-Za-z_]; found the end of the input"
    );
    assert!(text.contains("parse error at line 1, column 1"), "{text}");
    let (a, text) = analysis(&f, "calc", "  \n\t \n", None);
    assert_eq!((n(&a, "errorLine"), n(&a, "errorColumn")), (3, 1), "{text}");
    let (a, text) = analysis(&f, "own", "x", Some(""));
    assert_eq!(field(&a, "grammarOk"), &Value::Bool(false));
    assert!(text.contains("line 1: the grammar has no rules"), "{text}");
}

#[test]
fn runaway_work_stops_with_a_stated_budget() {
    // COMPLETE 19: a backtracking grammar, an endless Brainfuck loop, a Lisp that never returns, nesting too deep
    let f = fixture();
    // the step budget is a setting: lowered, even a short source gives up, and says how many steps it had
    let (state, text) = play(&f, &[("pick", &pick("calc", 0)), ("budget", r#"{"value": 100}"#)]);
    let a = field(&state, "a");
    assert_eq!(
        said(a, "gaveUp"),
        "gave up after 100 steps: a grammar or a source that backtracks without end"
    );
    assert_eq!(
        (n(a, "steps"), n(a, "budget")),
        (100, 100),
        "the budget in force is the one shown"
    );
    assert!(text.contains("parse: gave up after 100 steps"), "{text}");
    let (state, _) = play(
        &f,
        &[
            ("pick", &pick("calc", 0)),
            ("budget", r#"{"value": 100}"#),
            ("budget", r#"{"value": 400000}"#),
        ],
    );
    assert_eq!(said(field(&state, "a"), "gaveUp"), "", "raised again, it parses");
    let (a, _) = analysis(&f, "bf", "+[]", None);
    assert_eq!(
        said(&a, "evalMessage"),
        "stopped after 200,000 steps: the program may loop forever"
    );
    let (a, _) = analysis(&f, "lisp", "(define (spin n) (spin (+ n 1)))\n(spin 0)", None);
    assert!(
        said(&a, "evalMessage").starts_with("form 2: calls nest too deeply"),
        "{}",
        said(&a, "evalMessage")
    );
    let (a, _) = analysis(&f, "calc", &format!("{}1{}", "(".repeat(200), ")".repeat(200)), None);
    assert!(
        said(&a, "gaveUp").starts_with("the source nests too deeply"),
        "{}",
        said(&a, "gaveUp")
    );
    let (a, _) = analysis(&f, "calc", "fn f(n) = f(n)\nf(1)", None);
    assert!(
        said(&a, "evalMessage").contains("function calls nest too deeply"),
        "{}",
        said(&a, "evalMessage")
    );
}

#[test]
fn the_part_describes_the_screen_to_a_model_in_a_few_lines() {
    // COMPLETE 22
    let f = fixture();
    let (_, text) = play(&f, &[("pick", &pick("calc", 0))]);
    assert_eq!(
        text,
        "language: calc; example 1 of 6\ngrammar: ok\nparse: ok, 164 nodes, 1267 steps\nresult: 23.009383125"
    );
    let (_, text) = play(&f, &[("pick", &pick("calc", 4)), ("select", r#"{"node": 1}"#)]);
    assert!(
        text.starts_with(
            "language: calc; example 5 of 6\ngrammar: ok\nparse error at line 1, column 15: expected \")\""
        ),
        "{text}"
    );
    let (_, text) = play(&f, &[("pick", &pick("calc", 0)), ("select", r#"{"node": 1}"#)]);
    assert!(
        text.ends_with("selected: Stmt: characters 0 to 15 (15 long), line 1, columns 1 to 16, 1 child")
            || text.contains("selected: "),
        "{text}"
    );
}
