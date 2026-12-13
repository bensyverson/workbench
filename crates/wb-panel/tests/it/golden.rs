//! Holds the solver to the retired JS panel module: the retired JS parity job runs the JS over trees written as data and writes
//! what it solved, what it found and what the report says; each is rebuilt here from the same data.

use std::path::PathBuf;
use wb_base::{Value, canonical, parse, sha256_sri};
use wb_panel::pieces::{self, Column, Content, Row};
use wb_panel::{Child, Monospace, Node, Size, inspect, report, sends_of, ui};

fn golden(name: &str) -> Value {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/golden")
        .join(name);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| {
        panic!(
            "{}: {e}; the golden is a frozen fixture of a retired JS reference",
            path.display()
        )
    });
    parse(&text).unwrap_or_else(|e| panic!("{name}: {e:?}"))
}

fn field<'a>(v: &'a Value, key: &str) -> &'a Value {
    v.get(key).unwrap_or_else(|| panic!("golden case lacks {key}"))
}

fn is_undefined(v: &Value) -> bool {
    v.get("$").and_then(Value::as_str) == Some("undefined")
}

/// An argument that is JSON as it stands, or undefined.
fn raw(v: Option<&Value>) -> Option<&Value> {
    v.filter(|v| !is_undefined(v))
}

fn kid(v: &Value) -> Child {
    match v {
        Value::Null => Child::Null,
        v if is_undefined(v) => Child::Undefined,
        v if v.get("$").and_then(Value::as_str) == Some("value") => Child::Other(field(v, "value").clone()),
        v => Child::Node(build(v)),
    }
}

fn content(v: &Value) -> Content {
    match v {
        Value::Null => Content::Null,
        Value::String(s) => Content::Text(s.clone()),
        Value::Number(n) => Content::Number(*n),
        Value::Bool(b) => Content::Bool(*b),
        v => Content::Node(build(v)),
    }
}

fn text_of(v: &Value) -> String {
    match v {
        Value::Number(n) => wb_panel::stringify(&Value::Number(*n)),
        v => v.as_str().expect("a string").to_string(),
    }
}

/// The node a description names, made by `ui`.
fn build(d: &Value) -> Node {
    if let Some(kind) = d.get("gen").and_then(Value::as_str) {
        let count = |key: &str| field(d, key).as_f64().unwrap() as usize;
        return match kind {
            "nested" => {
                let send = ui::props([(
                    "send",
                    ui::props([("param", Value::string("p")), ("value", Value::Number(1.0))]),
                )]);
                let mut node = ui::button("go", Some(&send));
                for _ in 1..count("deep") {
                    node = ui::col(Some(&ui::props([])), vec![node.into()]);
                }
                node
            }
            "alternating" => {
                let mut node = ui::text("x", None);
                for i in 0..count("levels") {
                    node = if i % 2 == 1 {
                        ui::tabs(
                            Some(&ui::props([("labels", Value::Array(vec![Value::string("a")]))])),
                            vec![node.into()],
                        )
                    } else {
                        let cols = ui::props([("columns", Value::Array(vec![Value::string("fill")]))]);
                        ui::grid(
                            Some(&cols),
                            vec![ui::grid_row(Some(&ui::props([])), vec![node.into()]).into()],
                        )
                    };
                }
                node
            }
            other => panic!("no generator {other}"),
        };
    }
    let name = field(d, "ui").as_str().unwrap();
    let args = d.get("args").and_then(Value::as_array).unwrap_or(&[]);
    let arg = |i: usize| raw(args.get(i));
    let kids = || args.iter().skip(1).map(kid).collect::<Vec<_>>();
    match name {
        "row" => ui::row(arg(0), kids()),
        "col" => ui::col(arg(0), kids()),
        "grid" => ui::grid(arg(0), kids()),
        "gridRow" => ui::grid_row(arg(0), kids()),
        "tabs" => ui::tabs(arg(0), kids()),
        "text" => ui::text_value(arg(0), arg(1)),
        "button" => ui::button_value(arg(0), arg(1)),
        "slider" => ui::slider(arg(0)),
        "meter" => ui::meter(arg(0)),
        "space" => ui::space(arg(0)),
        "piece.heading" => {
            let note = arg(1).and_then(|o| o.get("note")).map(text_of);
            pieces::heading(args[0].as_str().unwrap(), note.as_deref())
        }
        "piece.badge" => pieces::badge(
            &text_of(&args[0]),
            arg(1).and_then(|o| o.get("tone")).and_then(Value::as_str),
        ),
        "piece.field" => pieces::field(args[0].as_str().unwrap(), content(&args[1]), arg(2)),
        "piece.empty" => pieces::empty(args[0].as_str().unwrap()),
        "piece.list" => {
            let items = field(d, "items").as_array().unwrap();
            let options = d.get("options");
            let message = options.and_then(|o| o.get("empty")).and_then(Value::as_str);
            pieces::list(
                items,
                |item, _| kid(item),
                message,
                options.and_then(|o| o.get("gap")).and_then(Value::as_f64),
            )
        }
        "piece.table" => {
            let columns: Vec<Column> = field(d, "columns")
                .as_array()
                .unwrap()
                .iter()
                .map(|c| Column {
                    label: field(c, "label").as_str().unwrap().to_string(),
                    width: Size::from_value(field(c, "width")).expect("a size"),
                    align: c.get("align").and_then(Value::as_str).map(str::to_string),
                    max_lines: c.get("maxLines").and_then(Value::as_f64).map(|n| n as usize),
                })
                .collect();
            let rows = field(d, "rows").as_array().unwrap();
            let make = |r: &Value, _| Row {
                cells: field(r, "cells").as_array().unwrap().iter().map(content).collect(),
                props: r.get("props").cloned(),
            };
            let message = d.get("options").and_then(|o| o.get("empty")).and_then(Value::as_str);
            pieces::table(&columns, rows, make, message)
        }
        other => panic!("no ui.{other}"),
    }
}

/// Where two values first differ, as a path.
fn first_diff(a: &Value, b: &Value, at: &str) -> Option<String> {
    match (a, b) {
        (Value::Object(x), Value::Object(y)) => {
            for (k, v) in x.iter() {
                match y.get(k) {
                    Some(w) => {
                        if let Some(d) = first_diff(v, w, &format!("{at}.{k}")) {
                            return Some(d);
                        }
                    }
                    None => return Some(format!("{at}.{k} is not in the golden")),
                }
            }
            y.keys()
                .find(|k| !x.contains_key(k.as_str()))
                .map(|k| format!("{at}.{k} is missing"))
        }
        (Value::Array(x), Value::Array(y)) => {
            for (i, (v, w)) in x.iter().zip(y).enumerate() {
                if let Some(d) = first_diff(v, w, &format!("{at}[{i}]")) {
                    return Some(d);
                }
            }
            (x.len() != y.len()).then(|| format!("{at}: {} entries, the golden has {}", x.len(), y.len()))
        }
        _ if canonical(a) == canonical(b) => None,
        _ => Some(format!("{at}: {} but the golden has {}", canonical(a), canonical(b))),
    }
}

fn same(name: &str, what: &str, ours: &Value, golden: &Value) {
    if let Some(d) = first_diff(ours, golden, what) {
        panic!("{name}: {d}");
    }
}

#[test]
#[ignore = "prerelease"]
fn solves_and_inspects_as_kit_panel_does() {
    let cases = golden("panel.json");
    let cases = cases.as_array().unwrap();
    assert!(cases.len() >= 200, "the corpus shrank");
    for case in cases {
        let name = field(case, "name").as_str().unwrap();
        let input = parse(field(case, "input").as_str().unwrap()).unwrap();
        let cell = field(&input, "cell");
        let (w, h) = (
            field(cell, "width").as_f64().unwrap(),
            field(cell, "height").as_f64().unwrap(),
        );
        let node = build(field(&input, "tree"));
        same(
            name,
            "sends",
            &Value::Array(sends_of(&node).iter().map(|s| s.to_value()).collect()),
            field(case, "sends"),
        );
        let Ok(inspected) = inspect(&node, w, h, &Monospace) else {
            assert_eq!(
                field(case, "throws"),
                &Value::Bool(true),
                "{name}: the golden solved it"
            );
            continue;
        };
        assert_eq!(field(case, "throws"), &Value::Bool(false), "{name}: the golden threw");
        let Value::Object(mut ours) = inspected.to_value() else {
            unreachable!()
        };
        if let Some(digest) = case.get("rootSha256") {
            let root = ours.remove("root").unwrap();
            assert_eq!(
                &Value::string(sha256_sri(canonical(&root).as_bytes())),
                digest,
                "{name}: root"
            );
        } else {
            same(
                name,
                "root",
                field(&Value::Object(ours.clone()), "root"),
                field(case, "root"),
            );
        }
        for key in ["cell", "diagnostics", "problems"] {
            same(name, key, ours.get(key).unwrap(), field(case, key));
        }
        let (lines, clean) = report(&inspected);
        let expected = field(case, "report");
        let ours = Value::Array(lines.iter().map(|l| Value::string(l.clone())).collect());
        match expected.get("linesSha256") {
            Some(digest) => assert_eq!(
                &Value::string(sha256_sri(canonical(&ours).as_bytes())),
                digest,
                "{name}: report.lines"
            ),
            None => same(name, "report.lines", &ours, field(expected, "lines")),
        }
        assert_eq!(Value::Bool(clean), *field(expected, "clean"), "{name}: clean");
    }
}

/// What `scripts/parity/rebless-panel-golden.mjs` reads: this crate's answer to every golden case, in the golden's
/// own fields (the digest where the golden holds one), written to the file `WB_REBLESS_OUT` names. A tool, not a test:
/// without the variable it does nothing.
#[test]
#[ignore = "tool: scripts/parity/rebless-panel-golden.mjs runs it"]
fn writes_panel_answers_for_rebless() {
    let Ok(out) = std::env::var("WB_REBLESS_OUT") else {
        return;
    };
    let cases = golden("panel.json");
    let mut answers = Vec::new();
    for case in cases.as_array().unwrap() {
        let name = field(case, "name").as_str().unwrap();
        let input = parse(field(case, "input").as_str().unwrap()).unwrap();
        let cell = field(&input, "cell");
        let (w, h) = (
            field(cell, "width").as_f64().unwrap(),
            field(cell, "height").as_f64().unwrap(),
        );
        let node = build(field(&input, "tree"));
        let Ok(inspected) = inspect(&node, w, h, &Monospace) else {
            answers.push(Value::object([
                ("name", Value::string(name)),
                ("throws", Value::Bool(true)),
            ]));
            continue;
        };
        let Value::Object(mut ours) = inspected.to_value() else {
            unreachable!()
        };
        let root = ours.remove("root").unwrap();
        let (lines, clean) = report(&inspected);
        let lines = Value::Array(lines.iter().map(|l| Value::string(l.clone())).collect());
        let mut answer = vec![
            ("name", Value::string(name)),
            ("throws", Value::Bool(false)),
            ("cell", ours.get("cell").unwrap().clone()),
            ("diagnostics", ours.get("diagnostics").unwrap().clone()),
            ("problems", ours.get("problems").unwrap().clone()),
            ("clean", Value::Bool(clean)),
        ];
        if case.get("rootSha256").is_some() {
            answer.push(("rootSha256", Value::string(sha256_sri(canonical(&root).as_bytes()))));
        } else {
            answer.push(("root", root));
        }
        if field(case, "report").get("linesSha256").is_some() {
            answer.push(("linesSha256", Value::string(sha256_sri(canonical(&lines).as_bytes()))));
        } else {
            answer.push(("lines", lines));
        }
        answers.push(Value::object(answer));
    }
    std::fs::write(out, canonical(&Value::Array(answers))).unwrap();
}

#[test]
fn measures_as_kit_panel_does() {
    use wb_panel::{Measure, graphemes, text_width, truncate, wrap};
    let cases = golden("measure.json");
    for case in cases.as_array().unwrap() {
        let text = field(case, "text").as_str().unwrap();
        let strings = |v: &[&str]| Value::Array(v.iter().map(|s| Value::string(*s)).collect());
        assert_eq!(
            strings(&graphemes(text)),
            *field(case, "graphemes"),
            "graphemes of {text:?}"
        );
        assert_eq!(
            Value::Number(text_width(&Monospace, text)),
            *field(case, "width"),
            "width of {text:?}"
        );
        let odd = Monospace.unmeasured(text);
        assert_eq!(
            strings(&odd.iter().map(String::as_str).collect::<Vec<_>>()),
            *field(case, "unmeasured"),
            "unmeasured of {text:?}"
        );
        let rooms = [0.0, 5.0, 7.0, 14.0, 22.0, 28.0, 50.0, 100.0, 200.0];
        let wraps = field(case, "wraps").as_array().unwrap();
        let cuts = field(case, "truncates").as_array().unwrap();
        for (i, room) in rooms.iter().enumerate() {
            let lines = wrap(&Monospace, text, *room);
            assert_eq!(
                strings(&lines.iter().map(String::as_str).collect::<Vec<_>>()),
                wraps[i],
                "wrap {text:?} in {room}"
            );
            let (cut, clipped) = truncate(&Monospace, text, *room);
            let ours = Value::Array(vec![
                Value::string(cut),
                Value::object([("clipped", Value::Bool(clipped))])
                    .get("clipped")
                    .cloned()
                    .unwrap(),
            ]);
            let theirs = field(&cuts[i], "text");
            assert_eq!(ours.as_array().unwrap()[0], *theirs, "truncate {text:?} in {room}");
            assert_eq!(
                ours.as_array().unwrap()[1],
                *field(&cuts[i], "clipped"),
                "truncate clipped {text:?} in {room}"
            );
        }
    }
}
