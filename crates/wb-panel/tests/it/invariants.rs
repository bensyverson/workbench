//! The invariants of the retired JS panel module's README that carry over, each as a test written in Rust. The goldens (golden.rs) hold
//! the solver to the JS answer case by case; these say the rule itself.

use wb_base::{Value, canonical, parse};
use wb_panel::codes::CODES;
use wb_panel::{
    Child, DEEPEST, Inspected, Measure, Monospace, Node, NodeType, ProblemKind, SCROLLBAR, Size, SolvedBox, graphemes,
    inspect, report, sends_of, solve, text_width, ui,
};

const CELL: (f64, f64) = (200.0, 100.0);

fn n(x: f64) -> Value {
    Value::Number(x)
}
fn s(x: &str) -> Value {
    Value::string(x)
}
fn t() -> Value {
    Value::Bool(true)
}
fn p<const N: usize>(entries: [(&str, Value); N]) -> Value {
    ui::props(entries)
}
fn text(x: &str) -> Child {
    ui::text(x, None).into()
}
fn col(props: &Value, kids: Vec<Child>) -> Node {
    ui::col(Some(props), kids)
}
fn look(node: &Node) -> Inspected {
    inspect(node, CELL.0, CELL.1, &Monospace).unwrap()
}
fn walk<'a>(b: &'a SolvedBox, out: &mut Vec<&'a SolvedBox>) {
    out.push(b);
    for c in &b.children {
        walk(c, out);
    }
}
fn boxes(b: &SolvedBox) -> Vec<&SolvedBox> {
    let mut out = Vec::new();
    walk(b, &mut out);
    out
}
fn items(count: usize) -> Vec<Child> {
    (0..count).map(|i| text(&format!("item {i}"))).collect()
}
fn codes(node: &Node) -> Vec<String> {
    solve(node, CELL.0, CELL.1, &Monospace)
        .unwrap()
        .diagnostics
        .into_iter()
        .map(|d| d.code)
        .collect()
}

#[test]
fn what_solve_returns_is_plain_data() {
    let send = p([("param", s("p")), ("value", n(1.0))]);
    let tabs = ui::tabs(Some(&p([("labels", Value::Array(vec![s("t")]))])), vec![text("b")]);
    let node = col(
        &p([]),
        vec![ui::button("a", Some(&p([("send", send)]))).into(), tabs.into()],
    );
    let value = look(&node).to_value();
    assert_eq!(canonical(&parse(&canonical(&value)).unwrap()), canonical(&value));
}

#[test]
fn a_mistake_does_not_stop_the_solve() {
    let node = col(
        &p([]),
        vec![
            ui::text("a", Some(&p([("colour", s("ink")), ("bold", t())]))).into(),
            text("b"),
        ],
    );
    let solved = solve(&node, CELL.0, CELL.1, &Monospace).unwrap();
    assert_eq!(solved.diagnostics.len(), 1);
    assert_eq!(
        (solved.diagnostics[0].code.as_str(), solved.diagnostics[0].path.as_str()),
        ("G002", "col/text[0]")
    );
    let first = &solved.root.children[0];
    assert_eq!(first.props.get("bold"), Some(&t()));
    assert!(first.props.get("colour").is_none());
    assert_eq!(solved.root.children.len(), 2);
}

#[test]
fn a_fix_is_offered_only_if_solving_with_it_adds_no_problem() {
    // The text's own raise to 137 would push the meter out, so the fix is the wrap, not the width.
    let job = |i: f64, name: &str| {
        let kids = vec![
            ui::text(name, Some(&p([("width", n(70.0))]))).into(),
            text("the owner of this render job!"),
            text("finished"),
            ui::meter(Some(&p([("min", n(0.0)), ("max", n(100.0)), ("value", n(10.0))]))).into(),
        ];
        ui::row(Some(&p([("key", n(i)), ("gap", n(6.0))])), kids)
    };
    let panel = col(
        &p([("pad", n(8.0))]),
        vec![job(1.0, "intro").into(), job(2.0, "title-sequence-final").into()],
    );
    let found = inspect(&panel, 360.0, 180.0, &Monospace).unwrap();
    let clipped = found
        .problems
        .iter()
        .find(|q| q.kind == ProblemKind::Clipped && q.path == "col/row[1]/text[0]")
        .unwrap();
    assert!(!clipped.fix.contains("width to 137"), "{}", clipped.fix);
    assert!(
        clipped
            .fix
            .starts_with("set wrap: true on col/row[1]/text[0]; or maxLines: 1"),
        "{}",
        clipped.fix
    );
}

#[test]
fn a_fix_that_is_offered_clears_its_problem_and_adds_none() {
    let panel = |w: f64| {
        ui::row(
            None,
            vec![
                col(&p([("width", n(w))]), vec![text("abcdefghij")]).into(),
                ui::space(None).into(),
            ],
        )
    };
    let before = look(&panel(40.0));
    assert_eq!(before.problems.len(), 1);
    assert!(
        before.problems[0].fix.contains("widen row/col[0] from 40 to 69"),
        "{}",
        before.problems[0].fix
    );
    assert!(look(&panel(69.0)).problems.is_empty());
}

#[test]
fn with_no_change_that_works_the_fix_says_so_and_gives_no_number_to_try() {
    let row = ui::row(
        None,
        (0..4)
            .map(|_| ui::space(Some(&p([("width", n(80.0)), ("height", n(4.0))]))).into())
            .collect(),
    );
    let found = look(&row);
    assert_eq!(found.problems.len(), 1);
    assert!(
        found.problems[0]
            .fix
            .starts_with("no one change tried here fixes this without a new problem")
    );
    assert!(found.problems[0].fix.contains("120 px"));
}

#[test]
fn only_the_first_20_problems_get_a_fix_tried_and_unmeasured_still_gets_its_words() {
    let later = "not tried: only the first 20 problems get a fix; fix those, then preview again";
    let rows = (0..25).map(|i| {
        let kids = vec![
            ui::text("a", Some(&p([("width", n(20.0))]))).into(),
            ui::text("abcdefgh", Some(&p([("width", n(20.0))]))).into(),
        ];
        ui::row(Some(&p([("key", n(i as f64)), ("gap", n(i as f64))])), kids).into()
    });
    let found = look(&col(&p([("height", s("fill")), ("scroll", t())]), rows.collect())).problems;
    assert!(found.len() > 20);
    assert!(found[..20].iter().all(|q| q.fix != later));
    assert!(found[20..].iter().all(|q| q.fix == later));
    let wide = (0..20).map(|i| {
        col(
            &p([("key", n(i as f64)), ("width", n(20.0 + i as f64))]),
            vec![text("abcdefghijk")],
        )
        .into()
    });
    let kids = wide.chain([text("漢")]).collect();
    let found = look(&col(&p([("height", s("fill")), ("scroll", t())]), kids)).problems;
    assert_eq!(found.len(), 21);
    assert_eq!(found[20].kind, ProblemKind::Unmeasured);
    assert!(found[20].fix.contains("spare room"));
}

/// The most boxes one inside another in a solved tree.
fn depth(b: &SolvedBox) -> usize {
    1 + b.children.iter().map(depth).max().unwrap_or(0)
}

fn nested(deep: usize) -> Node {
    let mut node = ui::button("go", Some(&p([("send", p([("param", s("p")), ("value", n(1.0))]))])));
    for _ in 1..deep {
        node = ui::col(None, vec![node.into()]);
    }
    node
}

#[test]
fn no_tree_deeper_than_200_boxes_is_ever_made() {
    let solved = solve(&nested(DEEPEST), CELL.0, CELL.1, &Monospace).unwrap();
    assert!(solved.diagnostics.is_empty());
    assert_eq!(boxes(&solved.root).last().unwrap().kind, NodeType::Button);
    assert_eq!(sends_of(&nested(DEEPEST)).len(), 1);
    for deep in [201, 3000, 50_000] {
        let tree = nested(deep);
        let solved = solve(&tree, CELL.0, CELL.1, &Monospace).unwrap();
        assert!(depth(&solved.root) <= DEEPEST, "{deep}");
        let found: Vec<_> = solved.diagnostics.iter().map(|d| d.code.as_str()).collect();
        assert_eq!(found, ["G009"], "{deep}");
        let last = *boxes(&solved.root).last().unwrap();
        assert_eq!(
            (last.kind, last.text.as_deref(), last.path.as_str()),
            (NodeType::Text, Some("…"), solved.diagnostics[0].path.as_str())
        );
        assert!(sends_of(&tree).is_empty());
        let inspected = look(&tree);
        assert!(!report(&inspected).1);
        assert!(inspected.problems.is_empty());
    }
}

#[test]
fn a_gridrow_is_never_what_is_left_out() {
    for levels in [132_usize, 133, 134, 2000] {
        let mut node = ui::text("x", None);
        for i in 0..levels {
            node = if i % 2 == 1 {
                ui::tabs(Some(&p([("labels", Value::Array(vec![s("a")]))])), vec![node.into()])
            } else {
                let row = ui::grid_row(None, vec![node.into()]);
                ui::grid(Some(&p([("columns", Value::Array(vec![s("fill")]))])), vec![row.into()])
            };
        }
        let solved = solve(&node, CELL.0, CELL.1, &Monospace).unwrap();
        assert!(depth(&solved.root) <= DEEPEST, "{levels}");
        assert!(solved.diagnostics.iter().all(|d| d.code == "G009"));
        assert_eq!(
            !solved.diagnostics.is_empty(),
            1 + levels + levels.div_ceil(2) > DEEPEST,
            "{levels}"
        );
    }
}

#[test]
fn a_node_holds_each_child_once() {
    let grid = ui::grid(
        Some(&p([("columns", Value::Array(vec![s("fill"), s("fill")]))])),
        vec![ui::grid_row(None, vec![text("a"), Child::Null]).into()],
    );
    let row = &grid.children[0];
    assert!(row.children.is_empty());
    assert_eq!(row.cells.len(), 2);
    assert!(row.cells[1].is_none());
    assert_eq!(grid.kids().len(), 1);
    assert_eq!(row.kids().len(), 1);
}

#[test]
fn like_siblings_are_one_problem_with_every_path() {
    let rows = (0..50).map(|i| {
        ui::row(
            Some(&p([("key", n(i as f64))])),
            vec![col(&p([("width", n(30.0))]), vec![text(&format!("a long name {i}"))]).into()],
        )
        .into()
    });
    let found = look(&col(&p([("height", s("fill")), ("scroll", t())]), rows.collect())).problems;
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].paths.len(), 50);
}

#[test]
fn the_tree_prints_siblings_once_only_from_four() {
    let like = |count: usize| {
        let rows = (0..count).map(|i| ui::row(Some(&p([("key", n(i as f64))])), vec![text("x")]).into());
        report(&look(&col(&p([]), rows.collect()))).0
    };
    assert!(like(3).iter().all(|l| !l.contains("more like")));
    assert!(like(4).iter().any(|l| l.contains("3 more like col/row[0]")));
}

#[test]
fn a_path_counts_from_0_drops_nulls_and_names_a_cell_by_its_column() {
    let node = col(&p([]), vec![Child::Null, text("a"), Child::Null, text("b")]);
    let paths: Vec<_> = boxes(&solve(&node, CELL.0, CELL.1, &Monospace).unwrap().root)
        .iter()
        .map(|b| b.path.clone())
        .collect();
    assert_eq!(paths, ["col", "col/text[0]", "col/text[1]"]);
    let grid = ui::grid(
        Some(&p([("columns", Value::Array(vec![n(30.0), n(30.0)]))])),
        vec![ui::grid_row(None, vec![Child::Null, text("a")]).into()],
    );
    assert_eq!(
        boxes(&solve(&grid, CELL.0, CELL.1, &Monospace).unwrap().root)[2].path,
        "grid/gridRow[0]/text[1]"
    );
}

#[test]
fn a_text_is_never_wider_than_the_solver_says() {
    for sample in ["abc", "ünï", "漢字", "😀", "שלום", "ไทย", "a\u{301}b", "αβγ"] {
        let em = graphemes(sample).len() as f64 * 0.62 * 11.0;
        assert!(
            Monospace.width(sample) >= em - 1e-9 || sample == "a\u{301}b",
            "{sample}"
        );
    }
    assert_eq!(text_width(&Monospace, "a"), 7.0);
    assert_eq!(Monospace.unmeasured("a漢漢😀"), ["漢", "😀"]);
    assert!(Monospace.unmeasured("abc ñ 30° … “q” €").is_empty());
}

#[test]
fn sizes_fit_never_wider_than_the_parent_and_a_row_overflows_instead_of_squeezing() {
    let long = "x".repeat(60);
    let node = col(&p([("pad", n(8.0))]), vec![text(&long)]);
    let solved = solve(&node, CELL.0, CELL.1, &Monospace).unwrap();
    assert_eq!(solved.root.children[0].w, 184.0);
    assert!(solved.root.children[0].lines.as_ref().unwrap()[0].text.ends_with('…'));
    let row = ui::row(None, vec![text(&"x".repeat(20)), text(&"y".repeat(20))]);
    let found = look(&row).problems;
    assert_eq!((found[0].kind, found[0].path.as_str()), (ProblemKind::Overflow, "row"));
    let solved = solve(&row, CELL.0, CELL.1, &Monospace).unwrap();
    assert_eq!(
        solved.root.children.iter().map(|c| c.w).collect::<Vec<_>>(),
        [137.0, 137.0]
    );
}

#[test]
fn a_scrolling_box_keeps_a_gutter_and_columns_that_fill_it_overflow() {
    assert_eq!(SCROLLBAR, 8.0);
    for count in [1, 30] {
        let rows = (0..count).map(|_| {
            ui::row(
                None,
                vec![ui::space(Some(&p([("width", s("fill")), ("height", n(15.0))]))).into()],
            )
            .into()
        });
        let node = col(
            &p([("height", s("fill")), ("scroll", t()), ("pad", n(2.0))]),
            rows.collect(),
        );
        let root = solve(&node, CELL.0, CELL.1, &Monospace).unwrap().root;
        assert_eq!((root.children[0].x, root.children[0].w), (2.0, 200.0 - 4.0 - SCROLLBAR));
    }
    let table = |last: f64, scroll: bool| {
        let grid = ui::grid(
            Some(&p([("columns", Value::Array(vec![n(100.0), n(last)]))])),
            vec![ui::grid_row(None, vec![text("code"), text("n")]).into()],
        );
        col(
            &p([("height", s("fill")), ("scroll", Value::Bool(scroll))]),
            vec![grid.into()],
        )
    };
    assert!(look(&table(100.0, false)).problems.is_empty());
    let found = look(&table(100.0, true)).problems;
    assert_eq!(found.len(), 1);
    assert!(found[0].fix.contains("from 100 to 92"), "{}", found[0].fix);
    assert!(look(&table(92.0, true)).problems.is_empty());
}

#[test]
fn a_scrolling_box_needs_a_height() {
    assert_eq!(codes(&col(&p([("scroll", t())]), vec![text("a")])), ["G005"]);
    assert_eq!(
        codes(&col(&p([("scroll", t()), ("height", s("fit"))]), vec![text("a")])),
        ["G005"]
    );
    let fine = col(&p([("scroll", t()), ("height", s("fill"))]), vec![text("a")]);
    assert!(codes(&fine).is_empty());
    let solved = solve(&col(&p([("scroll", t())]), vec![text("a")]), CELL.0, CELL.1, &Monospace).unwrap();
    assert!(solved.root.props.get("scroll").is_none());
}

#[test]
fn fill_in_a_box_sized_by_its_content_takes_the_content() {
    let node = col(
        &p([]),
        vec![
            col(&p([("height", s("fill"))]), vec![text("a")]).into(),
            col(&p([("height", s("fill"))]), vec![]).into(),
        ],
    );
    let root = solve(&node, CELL.0, CELL.1, &Monospace).unwrap().root;
    assert_eq!((root.h, root.children[0].h, root.children[1].h), (15.0, 15.0, 0.0));
}

#[test]
fn a_cell_that_is_not_two_sizes_is_a_mistake_of_the_caller() {
    let node = ui::text("a", None);
    for (w, h) in [(f64::NAN, 10.0), (-5.0, 10.0), (10.0, f64::INFINITY), (1e9, 10.0)] {
        assert!(solve(&node, w, h, &Monospace).is_err(), "{w} x {h}");
        assert!(inspect(&node, w, h, &Monospace).is_err());
    }
    assert_eq!(solve(&node, 0.0, 0.0, &Monospace).unwrap().root.w, 0.0);
}

#[test]
fn each_code_has_a_text_and_something_that_gives_it() {
    let given: Vec<&str> = CODES.iter().map(|c| c.code).collect();
    assert_eq!(
        given,
        ["G001", "G002", "G003", "G004", "G005", "G006", "G007", "G008", "G009"]
    );
    let bad = |name: &str, v: Value| ui::text("a", Some(&p([(name, v)])));
    assert_eq!(codes(&ui::col(Some(&n(5.0)), vec![])), ["G001"]);
    assert_eq!(codes(&bad("colour", s("ink"))), ["G002"]);
    assert_eq!(codes(&bad("width", s("wide"))), ["G003"]);
    assert_eq!(codes(&bad("color", s("red"))), ["G004"]);
    assert_eq!(codes(&col(&p([("scroll", t())]), vec![])), ["G005"]);
    assert_eq!(codes(&ui::button("a", None)), ["G006"]);
    assert_eq!(codes(&ui::col(None, vec![Child::Other(n(5.0))])), ["G007"]);
    assert_eq!(
        codes(&ui::col(
            None,
            vec![
                ui::text("a", Some(&p([("key", n(1.0))]))).into(),
                ui::text("b", Some(&p([("key", n(1.0))]))).into()
            ]
        )),
        ["G008"]
    );
    assert_eq!(codes(&nested(300)), ["G009"]);
}

#[test]
fn what_a_caller_measures_is_what_the_solver_uses() {
    /// Every character 10 px, and nothing a guess except an x.
    struct Tens;
    impl Measure for Tens {
        fn width(&self, text: &str) -> f64 {
            graphemes(text).len() as f64 * 10.0
        }
        fn unmeasured(&self, text: &str) -> Vec<String> {
            text.chars().filter(|c| *c == 'x').take(1).map(String::from).collect()
        }
    }
    let node = col(&p([]), vec![text("abcd"), text("xy")]);
    let solved = solve(&node, 200.0, 100.0, &Tens).unwrap();
    assert_eq!(solved.root.children[0].lines.as_ref().unwrap()[0].w, 40.0);
    let found = inspect(&node, 200.0, 100.0, &Tens).unwrap().problems;
    assert_eq!(
        found.iter().map(|q| q.kind).collect::<Vec<_>>(),
        [ProblemKind::Unmeasured]
    );
    assert_eq!(found[0].path, "col/text[1]");
    let mono = solve(&node, 200.0, 100.0, &Monospace).unwrap();
    assert_eq!(mono.root.children[0].lines.as_ref().unwrap()[0].w, 28.0);
}

#[test]
fn nothing_observable_depends_on_a_hash_order() {
    let rows = (0..30).map(|i| {
        let kids = vec![
            ui::text("a", Some(&p([("width", n(20.0))]))).into(),
            ui::text(
                &format!("abcdefgh {i}"),
                Some(&p([("width", n(20.0 + (i % 5) as f64))])),
            )
            .into(),
        ];
        ui::row(Some(&p([("key", n(i as f64)), ("gap", n((i % 7) as f64))])), kids).into()
    });
    let node = col(&p([("height", s("fill")), ("scroll", t())]), rows.collect());
    let first = report(&look(&node));
    for _ in 0..25 {
        assert_eq!(report(&look(&node)), first);
    }
}

#[test]
fn inspecting_leaves_the_tree_as_it_was() {
    let node = col(
        &p([]),
        vec![
            text(&"x".repeat(60)),
            col(&p([("height", s("fill"))]), items(20)).into(),
        ],
    );
    let before = format!("{node:?}");
    look(&node);
    assert_eq!(format!("{node:?}"), before);
}

#[test]
fn report_is_clean_only_with_no_error_and_no_problem() {
    assert!(report(&look(&ui::text("a", None))).1);
    assert!(!report(&look(&ui::text(&"x".repeat(60), None))).1);
    assert!(!report(&look(&ui::text("a", Some(&p([("colour", s("ink"))]))))).1);
    assert_eq!(
        report(&look(&ui::text("a", None))).0.last().map(String::as_str),
        Some("problems: none")
    );
}

#[test]
fn sends_of_names_every_send_with_its_path_and_a_sliders_range() {
    let send = p([("param", s("q"))]);
    let slider = ui::slider(Some(&p([
        ("min", n(0.0)),
        ("max", n(5.0)),
        ("value", n(1.0)),
        ("step", n(0.5)),
        ("send", send),
    ])));
    let button = ui::button(
        "go",
        Some(&p([
            ("send", p([("param", s("p")), ("value", n(1.0))])),
            ("disabled", t()),
        ])),
    );
    let sites = sends_of(&col(&p([]), vec![slider.into(), button.into()]));
    assert_eq!(sites.len(), 2);
    assert_eq!(
        (sites[0].path.as_str(), sites[0].range),
        ("col/slider[0]", Some((0.0, 5.0, Some(0.5))))
    );
    assert_eq!(
        (sites[1].path.as_str(), sites[1].disabled, sites[1].range),
        ("col/button[1]", true, None)
    );
}

#[test]
fn sizes_read_and_write_as_values() {
    for size in [Size::Px(12.0), Size::Fit, Size::Fill, Size::Weight(3.0)] {
        assert_eq!(Size::from_value(&size.to_value()), Some(size));
    }
    assert_eq!(Size::from_value(&n(2e6)), None);
    assert_eq!(Size::from_value(&p([("fill", n(0.0))])), None);
}

/// The page measured the lens header at 7.2 px a character (Lens Bench, a 260 px pane).
struct Page;
impl Measure for Page {
    fn width(&self, text: &str) -> f64 {
        text.chars().count() as f64 * 7.2
    }
    fn unmeasured(&self, _: &str) -> Vec<String> {
        vec![]
    }
}

#[test]
fn two_fields_in_a_row_wider_than_the_pane_are_a_finding_not_a_silent_overlap() {
    let field = |name: &str, v: &str| ui::row(Some(&p([("gap", n(8.0))])), vec![text(name), text(v)]);
    let row = ui::row(
        Some(&p([("gap", n(16.0))])),
        vec![
            field("focal length", "116.81").into(),
            field("back focus", "113.27").into(),
        ],
    );
    let tree = col(&p([("pad", n(8.0))]), vec![row.into()]);
    let found = inspect(&tree, 260.0, 220.0, &Page).unwrap();
    assert!(
        found.problems.iter().any(|f| f.kind == ProblemKind::Overflow),
        "{:?}",
        found.problems
    );
}
