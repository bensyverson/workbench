//! The stage 2 dogfood's four legs, run for the first time: scripted inputs into each, with the
//! text and outputs asserted from the task texts (`scripts/bench-pkg-dogfood/tasks/`), not from
//! what the legs happen to do. A leg's own bug is a finding (reported with the leaf), not a reason
//! to change the run. `analyze.bench` is the kit's stand-in, so a playground's analysis is all
//! defaults: what is asserted is what the Program does around it.

mod common;
#[path = "legs/mod.rs"]
mod leg_files;
use common::{json, s};
use leg_files::{checked_leg, leg_dir};
use wb_base::Value;
use wb_run::{Clock, Input, PortKind, Run, RunOptions, replay};

// ---- the language playground ----

/// A playground leg and the names its state gives what the task lists.
struct Play {
    leg: &'static str,
    program: &'static str,
    source: &'static str,
    selected: &'static str,
    depth: &'static str,
    folding: &'static str,
    example: &'static str,
}

const PLAYS: [Play; 2] = [
    Play {
        leg: "langplay-sonnet",
        program: "lisp",
        source: "source",
        selected: "selected",
        depth: "depth",
        folding: "simplify",
        example: "example",
    },
    Play {
        leg: "langplay-haiku",
        // FINDING: the task names the Program `lisp`; the leg named it `playground`.
        program: "playground",
        source: "sourceText",
        selected: "selected",
        depth: "levels",
        folding: "folds",
        example: "exampleNo",
    },
];

fn languages() -> Value {
    let text = std::fs::read_to_string(leg_dir("langplay-sonnet").join("data/languages.json")).unwrap();
    wb_base::parse(&text).unwrap()
}

/// A sample's source and grammar (its own, else the language's `.peg`), as the task says a pick
/// loads them.
fn sample(lang: &str, n: usize) -> (String, String) {
    let all = languages();
    let l = all
        .get("languages")
        .and_then(Value::as_array)
        .unwrap()
        .iter()
        .find(|l| l.get("id").and_then(Value::as_str) == Some(lang))
        .unwrap()
        .clone();
    let smp = l.get("samples").and_then(Value::as_array).unwrap()[n].clone();
    let peg = std::fs::read_to_string(leg_dir("langplay-sonnet").join(format!("data/{lang}.peg"))).unwrap();
    let grammar = smp.get("grammar").and_then(Value::as_str).map_or(peg, str::to_string);
    (smp.get("source").and_then(Value::as_str).unwrap().to_string(), grammar)
}

fn play(p: &Play) -> Run<'static> {
    Run::start(checked_leg(p.leg, "playground.bench"), p.program, RunOptions::default()).unwrap()
}

fn field(run: &Run, name: &str) -> Value {
    run.state_json()
        .get(name)
        .cloned()
        .unwrap_or_else(|| panic!("no state field {name}"))
}

fn ev(t: (i64, i64), case: &str, value: &str) -> Input {
    Input::event(s(t.0, t.1), case, json(value))
}

#[test]
fn a_playground_opens_on_its_programs_language_example_depth_and_folding() {
    for p in &PLAYS {
        let mut run = play(p);
        assert_eq!(
            run.clock(),
            Clock::Demand,
            "{}: it steps only when an input arrives",
            p.leg
        );
        let PortKind::EventIn { cases: Some(cases), .. } = &run.ports()[0].kind else {
            panic!("{}: one union input keeps the order across the six", p.leg);
        };
        assert_eq!(
            cases,
            &["source", "grammar", "pick", "select", "depth", "simplify"],
            "{}",
            p.leg
        );
        let text = run.text().unwrap();
        let first = text.lines().next().unwrap();
        assert!(
            first.contains("lisp") && first.contains("example 2 of 6"),
            "{}: {first}",
            p.leg
        );
        let (source, grammar) = sample("lisp", 1);
        assert_eq!(field(&run, p.source), Value::string(source), "{}", p.leg);
        let g = run.state_json();
        assert!(
            wb_base::canonical(&g).contains(&wb_base::canonical(&Value::string(grammar))),
            "{}",
            p.leg
        );
        assert_eq!(field(&run, p.depth), Value::Number(12.0), "{}", p.leg);
        assert_eq!(field(&run, p.folding), Value::Bool(false), "{}", p.leg);
        assert_eq!(field(&run, p.selected), Value::Number(-1.0), "{}", p.leg);
        // Eight value outputs; the language last picked first among them.
        let outs = run.outputs();
        assert_eq!(outs.len(), 8, "{}", p.leg);
        assert_eq!(outs[0].1.as_str(), "lisp", "{}", p.leg);
        // The stand-in analysis parsed nothing: line and column are its 0s.
        assert!(text.contains("grammar: not usable"), "{}: {text}", p.leg);
        assert!(text.contains("parse error at line 0, column 0: "), "{}: {text}", p.leg);
    }
}

#[test]
fn a_pick_loads_an_example_and_one_out_of_range_loads_example_0() {
    for p in &PLAYS {
        let mut run = play(p);
        run.input(ev((1, 1), "select", r#"{"node": 3}"#)).unwrap();
        run.input(ev((2, 1), "pick", r#"{"language": "json", "example": 99}"#))
            .unwrap();
        run.run_until(s(3, 1)).unwrap();
        assert_eq!(run.outputs()[0].1.as_str(), "json", "{}", p.leg);
        assert_eq!(field(&run, p.example), Value::Number(0.0), "{}", p.leg);
        assert_eq!(field(&run, p.source), Value::string(sample("json", 0).0), "{}", p.leg);
        assert_eq!(
            field(&run, p.selected),
            Value::Number(-1.0),
            "{}: replacing the language clears it",
            p.leg
        );
        let text = run.text().unwrap();
        assert!(
            text.lines().next().unwrap().contains("example 1 of 6"),
            "{}: {text}",
            p.leg
        );
    }
}

#[test]
fn a_pick_of_an_unknown_language_changes_nothing() {
    // Sonnet's `pick` carries the language as a `Lang` name, so the run refuses the record as it
    // is logged; Haiku's carries text, and its step leaves the state as it was.
    let mut run = play(&PLAYS[0]);
    let e = run
        .input(ev((1, 1), "pick", r#"{"language": "cobol", "example": 0}"#))
        .unwrap_err();
    assert_eq!(e.code, "N012");
    assert!(e.message.contains("`cobol` is not a Lang"), "{}", e.message);
    let mut run = play(&PLAYS[1]);
    let before = run.state_json();
    run.input(ev((1, 1), "pick", r#"{"language": "cobol", "example": 0}"#))
        .unwrap();
    run.run_until(s(2, 1)).unwrap();
    assert_eq!(run.hashes().len(), 1);
    assert_eq!(run.state_json(), before);
}

#[test]
fn records_of_one_step_apply_in_the_order_sent_across_the_six_inputs() {
    for p in &PLAYS {
        // A select after a pick stands; a pick after a select clears it.
        let mut run = play(p);
        run.input(ev((1, 1), "pick", r#"{"language": "calc", "example": 0}"#))
            .unwrap();
        run.input(ev((1, 1), "select", r#"{"node": 5}"#)).unwrap();
        run.run_until(s(1, 1)).unwrap();
        assert_eq!(field(&run, p.selected), Value::Number(5.0), "{}", p.leg);
        assert!(run.text().unwrap().contains("selected: "), "{}", p.leg);
        run.input(ev((2, 1), "select", r#"{"node": 4}"#)).unwrap();
        run.input(ev((2, 1), "pick", r#"{"language": "calc", "example": 1}"#))
            .unwrap();
        run.run_until(s(2, 1)).unwrap();
        assert_eq!(field(&run, p.selected), Value::Number(-1.0), "{}", p.leg);
        assert!(!run.text().unwrap().contains("selected: "), "{}", p.leg);
    }
}

#[test]
fn an_edit_clears_the_selection_and_an_equal_record_changes_nothing() {
    for p in &PLAYS {
        let mut run = play(p);
        let (source, _) = sample("lisp", 1);
        run.input(ev((1, 1), "select", r#"{"node": 2}"#)).unwrap();
        let same = wb_base::canonical(&Value::object([("text", Value::string(source))]));
        run.input(ev((2, 1), "source", &same)).unwrap();
        run.run_until(s(2, 1)).unwrap();
        assert_eq!(
            field(&run, p.selected),
            Value::Number(2.0),
            "{}: an equal source",
            p.leg
        );
        run.input(ev((3, 1), "grammar", r#"{"text": "start <- 'x'"}"#)).unwrap();
        run.run_until(s(3, 1)).unwrap();
        assert_eq!(field(&run, p.selected), Value::Number(-1.0), "{}: a new grammar", p.leg);
    }
}

#[test]
fn depth_is_rounded_and_held_to_1_to_24_and_simplify_sets_folding() {
    for p in &PLAYS {
        let mut run = play(p);
        for (k, (sent, held)) in [(30.4, 24.0), (0.4, 1.0), (7.5, 8.0), (-3.0, 1.0)]
            .into_iter()
            .enumerate()
        {
            let t = k as i64 + 1;
            run.input(Input::event(
                s(t, 1),
                "depth",
                Value::object([("levels", Value::Number(sent))]),
            ))
            .unwrap();
            run.run_until(s(t, 1)).unwrap();
            assert_eq!(field(&run, p.depth), Value::Number(held), "{}: {sent}", p.leg);
        }
        run.input(ev((9, 1), "simplify", r#"{"on": true}"#)).unwrap();
        run.run_until(s(9, 1)).unwrap();
        assert_eq!(field(&run, p.folding), Value::Bool(true), "{}", p.leg);
    }
}

#[test]
fn a_burst_past_the_max_finishes_in_the_next_steps_with_the_last_edit_in_force() {
    for p in &PLAYS {
        let mut run = play(p);
        for k in 1..=10 {
            run.input(ev((1, 1), "source", &format!(r#"{{"text": "(+ {k} 1)"}}"#)))
                .unwrap();
        }
        run.run_until(s(2, 1)).unwrap();
        assert_eq!(field(&run, p.source), Value::string("(+ 10 1)"), "{}", p.leg);
        let steps: Vec<String> = run.hashes().iter().map(|h| h.t.text()).collect();
        let max = match &run.ports()[0].kind {
            PortKind::EventIn { max, .. } => *max,
            _ => 0,
        };
        let want: &[&str] = if max >= 10 { &["1/1"] } else { &["1/1", "1001/1000"] };
        assert_eq!(steps, want, "{} (max {max})", p.leg);
    }
}

#[test]
fn a_scripted_playground_run_replays_with_the_same_hashes() {
    for p in &PLAYS {
        let mut run = play(p);
        run.input(ev((1, 2), "pick", r#"{"language": "logic", "example": 2}"#))
            .unwrap();
        run.input(ev((1, 1), "select", r#"{"node": 1}"#)).unwrap();
        run.input(ev((3, 2), "depth", r#"{"levels": 3}"#)).unwrap();
        run.input(ev((2, 1), "grammar", r#"{"text": "x <- 'y'"}"#)).unwrap();
        run.run_until(s(3, 1)).unwrap();
        assert_eq!(run.hashes().len(), 4, "{}", p.leg);
        let rp = replay(
            checked_leg(p.leg, "playground.bench"),
            &run.record(),
            Default::default(),
        )
        .unwrap();
        assert!(rp.diverged.is_none(), "{}: {:?}", p.leg, rp.diverged);
    }
}

// ---- the data workbench ----

const DATA_LEGS: [&str; 2] = ["data-sonnet", "data-haiku"];

fn sales(leg: &str) -> Run<'static> {
    Run::start(checked_leg(leg, "sales.bench"), "sales", RunOptions::default()).unwrap()
}

/// The task's tables from the CSV, computed here: `big` keeps rows with a units number of at
/// least `min` and not returned, adding revenue (units times price, empty when either is) and
/// month; `monthly` groups `big` by month and region, sums revenue, counts rows and means the
/// price, sorted by revenue descending, the first 24. Each row as the text prints it.
fn expected(min: f64) -> (usize, Vec<String>) {
    let csv = std::fs::read_to_string(leg_dir("data-sonnet").join("data/sales.csv")).unwrap();
    struct Big {
        month: String,
        region: String,
        revenue: Option<f64>,
        price: Option<f64>,
    }
    let mut big = Vec::new();
    for line in csv.lines().skip(1) {
        let c: Vec<&str> = line.split(',').collect();
        let units: Option<f64> = c[2].parse().ok();
        let price: Option<f64> = c[3].parse().ok();
        if units.is_none_or(|u| u < min) || c[4] == "true" {
            continue;
        }
        big.push(Big {
            month: c[0][..7].to_string(),
            region: c[1].to_string(),
            revenue: units.zip(price).map(|(u, p)| u * p),
            price,
        });
    }
    let mut groups: Vec<(String, String, Vec<&Big>)> = Vec::new();
    for b in &big {
        match groups.iter_mut().find(|g| g.0 == b.month && g.1 == b.region) {
            Some(g) => g.2.push(b),
            None => groups.push((b.month.clone(), b.region.clone(), vec![b])),
        }
    }
    let mut rows: Vec<(f64, String)> = groups
        .iter()
        .map(|(m, r, bs)| {
            let revenue: f64 = bs.iter().filter_map(|b| b.revenue).fold(0.0, |a, x| a + x);
            let prices: Vec<f64> = bs.iter().filter_map(|b| b.price).collect();
            let mean = match prices.len() {
                0 => "-".to_string(),
                n => format!("{}", prices.iter().fold(0.0, |a, x| a + x) / n as f64),
            };
            (revenue, format!("{m} | {r} | {revenue} | {} | {mean}", bs.len()))
        })
        .collect();
    rows.sort_by(|a, b| b.0.total_cmp(&a.0));
    rows.truncate(24);
    (big.len(), rows.into_iter().map(|(_, t)| t).collect())
}

/// The text's lines for one table: its count line and the rows after it.
fn table_lines(text: &str, table: &str) -> (String, Vec<String>) {
    let mut lines = text.lines().skip_while(|l| !l.starts_with(&format!("{table}: ")));
    let head = lines.next().unwrap_or_default().to_string();
    let rows = lines.take_while(|l| !l.contains(" rows")).map(str::to_string).collect();
    (head, rows)
}

#[test]
fn the_sales_analysis_computes_its_tables_at_init() {
    let (big, monthly) = expected(50.0);
    for leg in DATA_LEGS {
        let mut run = sales(leg);
        assert_eq!(run.clock(), Clock::Demand, "{leg}");
        let text = run.text().unwrap();
        assert_eq!(table_lines(&text, "big").0, format!("big: {big} rows"), "{leg}");
        let (head, rows) = table_lines(&text, "monthly");
        assert_eq!(head, format!("monthly: {} rows", monthly.len()), "{leg}");
        assert_eq!(rows, monthly[..5], "{leg}");
        assert_eq!(run.outputs().len(), 1);
        assert_eq!(
            run.output_json("picked"),
            Some(Value::string("")),
            "{leg}: nothing picked"
        );
    }
}

#[test]
fn a_param_change_steps_the_analysis_and_every_table_is_computed_again() {
    let (big, monthly) = expected(300.0);
    for leg in DATA_LEGS {
        let mut run = sales(leg);
        let names: Vec<String> = run.params().iter().map(|p| p.name.clone()).collect();
        assert_eq!(names, ["minUnits"], "{leg}");
        run.input(Input::param(s(1, 1), "minUnits", json("300"))).unwrap();
        assert_eq!(
            run.input(Input::param(s(2, 1), "minUnits", json("501")))
                .unwrap_err()
                .code,
            "N008"
        );
        run.run_until(s(2, 1)).unwrap();
        assert_eq!(run.hashes().len(), 1, "{leg}: a param change is a step on demand");
        let text = run.text().unwrap();
        assert_eq!(table_lines(&text, "big").0, format!("big: {big} rows"), "{leg}");
        let (head, rows) = table_lines(&text, "monthly");
        assert_eq!(head, format!("monthly: {} rows", monthly.len()), "{leg}");
        assert_eq!(rows, monthly[..5.min(monthly.len())], "{leg}");
    }
}

#[test]
fn a_pick_shows_the_picked_row_and_the_latest_of_a_step_wins() {
    let (_, monthly) = expected(50.0);
    for leg in DATA_LEGS {
        let mut run = sales(leg);
        run.input(ev((1, 1), "pick", r#"{"table": "monthly", "row": 0}"#))
            .unwrap();
        run.run_until(s(1, 1)).unwrap();
        assert_eq!(
            run.output_json("picked"),
            Some(Value::string(monthly[0].clone())),
            "{leg}"
        );
        for row in [3, 1, 2] {
            run.input(Input::event(
                s(2, 1),
                "pick",
                Value::object([("table", Value::string("monthly")), ("row", Value::Number(row as f64))]),
            ))
            .unwrap();
        }
        run.run_until(s(2, 1)).unwrap();
        assert_eq!(
            run.output_json("picked"),
            Some(Value::string(monthly[2].clone())),
            "{leg}"
        );
        // A table the Program does not declare is no name of its kind: refused as it is logged.
        let e = run
            .input(ev((3, 1), "pick", r#"{"table": "weekly", "row": 0}"#))
            .unwrap_err();
        assert_eq!(e.code, "N012", "{leg}: {e:?}");
    }
}

#[test]
fn a_scripted_analysis_run_replays_with_the_same_hashes() {
    for leg in DATA_LEGS {
        let mut run = sales(leg);
        run.input(Input::param(s(1, 2), "minUnits", json("120"))).unwrap();
        run.input(ev((1, 1), "pick", r#"{"table": "big", "row": 4}"#)).unwrap();
        run.input(Input::param(s(3, 2), "minUnits", json("10"))).unwrap();
        run.run_until(s(2, 1)).unwrap();
        assert_eq!(run.hashes().len(), 3, "{leg}");
        let rp = replay(checked_leg(leg, "sales.bench"), &run.record(), Default::default()).unwrap();
        assert!(rp.diverged.is_none(), "{leg}: {:?}", rp.diverged);
    }
}
