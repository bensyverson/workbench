//! The playground in the open page (`examples/playground/`, leaf IM6MxK): a package's data files reach the run, a native
//! control a view plays shows what the state keeps, and what a person does (typing in a box, clicking a tree row or a
//! starter) is played into the page's run as the browser's events would, through `SessionRun`.

use crate::playground::{ENTRY_PATH, ROOT, entry, sources, walk};
use std::fs;
use std::path::Path;
use wb_base::{Value, parse};

// ---- the page: a package's data files reach the run ----

use wb_abi::schema::job_kind;
use wb_abi::{RunFile, RunJob};
use wb_core::session_run::SessionRun;
use wb_core::texts::{Doc, Open, PackageDoc, Role, Texts};

/// The playground as the page's run job holds it: the workbench file and every file of the package under its name.
fn playground_job(n: u32) -> RunJob {
    let pkg = Path::new(ROOT).join("packages/langplay");
    let mut files = Vec::new();
    walk(&pkg, &pkg, &mut files);
    RunJob {
        job: n,
        name: ENTRY_PATH.into(),
        text: entry(),
        step: n,
        kind: job_kind::TEXT,
        files: files
            .into_iter()
            .filter(|(p, _)| p != "wb-package.json")
            .map(|(p, bytes)| RunFile {
                pkg: 1,
                path: format!("langplay/{p}"),
                bytes: (String::from_utf8(bytes).expect("UTF-8")).into(),
            })
            .collect(),
        ..RunJob::default()
    }
}

#[test]
fn a_package_with_data_files_opens_its_views_in_the_page() {
    let mut s = SessionRun::new();
    let a = s.take(&playground_job(1), None);
    let why: Vec<&str> = a.report.diags.iter().map(|d| d.message.as_str()).collect();
    assert!(why.is_empty(), "{why:?}");
    let views = a.report.views.expect("the workbench has views");
    assert_eq!(
        views,
        [
            "lp.view.bar",
            "lp.view.grammarBox",
            "lp.view.sourceBox",
            "lp.view.result",
            "lp.view.tree",
            "lp.view.map",
            "lp.view.errors",
            "lp.view.rules",
            "lp.view.help"
        ]
    );
}

#[test]
fn the_open_workbench_hands_the_run_its_modules_its_data_files_and_its_manifest() {
    let hash = "sha256-poCJyz7xME01rnlyZDYSje9b9xJ/drhcWTvv/tr8Y8g=";
    let manifest = format!(
        r#"{{"name": "grammar", "version": "0.1.0", "modules": ["lang.bench"], "files": {{"lang.bench": "{hash}", "data/table.json": "{hash}", "data/rules.peg": "{hash}"}}}}"#
    );
    let doc = |path: &str, text: &str| Doc {
        path: path.into(),
        bytes: text.as_bytes().to_vec(),
    };
    let t = Texts::open(Open {
        book: Vec::new(),
        program: Some(("main.bench".into(), "bench 1\n".into())),
        packages: vec![crate::honest::honest(PackageDoc {
            label: "grammar".into(),
            files: vec![
                doc("wb-package.json", &manifest),
                doc("lang.bench", "bench 1\n"),
                doc("data/table.json", "{}\n"),
                doc("data/rules.peg", "Start = \"a\"\n"),
            ],
        })],
    });
    let roles: Vec<Role> = (0..t.len()).filter_map(|i| t.get(i)).map(|x| x.role).collect();
    assert!(roles.contains(&Role::Data) && roles.contains(&Role::Other), "{roles:?}");
    let sent: Vec<String> = t.run_files().into_iter().map(|f| f.path).collect();
    assert_eq!(
        sent,
        [
            "grammar/lang.bench",
            "grammar/data/table.json",
            "grammar/data/rules.peg",
            "grammar/wb-package.json"
        ]
    );
}

// ---- the page: a native control a view plays shows what the state keeps ----

use wb_abi::Patch;

/// The value property patches of a drawn view, in order.
fn value_props(patches: &[Patch]) -> Vec<String> {
    patches
        .iter()
        .filter_map(|p| match p {
            Patch::Prop { name, value, .. } if name == "value" => Some(value.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn the_boxes_a_view_plays_show_the_grammar_and_the_source_the_state_keeps() {
    let mut s = SessionRun::new();
    let a = s.take(&playground_job(1), None);
    assert!(a.report.views.is_some());
    // every pane is drawn at once, in the order the page places them
    let shown = value_props(&s.show(0));
    assert!(
        shown
            .iter()
            .any(|v| v.starts_with("# A calculator with variables and functions")),
        "grammar box"
    );
    assert!(shown.iter().any(|v| v.starts_with("let rate = 0.07")), "source box");
    // the tree's depth slider shows the depth the state keeps
    assert!(shown.contains(&"24".to_owned()), "depth slider");
}

// ---- the page: what a person does, played into the open page ----

use wb_abi::Event;
use wb_abi::schema::event;

fn pointer(kind: u32, node: u32) -> Event {
    Event {
        node,
        target: node,
        kind,
        mods: 0,
        pointer: 1,
        x: 0.0,
        y: 0.0,
        box_w: 0.0,
        box_h: 0.0,
        value: String::new(),
        under: Vec::new(),
    }
}

/// The frames after an event: the run takes what was sent and the views redraw.
fn settle(s: &mut SessionRun, mut out: Vec<Patch>) -> Vec<Patch> {
    for k in 1..=4 {
        out.extend(s.frame(f64::from(k) * 16.0).patches);
    }
    out
}

/// A click: the press, then the activation.
fn click(s: &mut SessionRun, node: u32) -> Vec<Patch> {
    let mut out = s.bench_event(&pointer(event::POINTER_DOWN, node)).unwrap_or_default();
    out.extend(
        s.bench_event(&pointer(event::ACTIVATE, node))
            .expect("the click is answered"),
    );
    settle(s, out)
}

/// Types `text` into a box: the whole value, as the page sends it at each keystroke.
fn type_into(s: &mut SessionRun, node: u32, text: &str) -> Vec<Patch> {
    let ev = Event {
        value: text.into(),
        ..pointer(event::INPUT, node)
    };
    let out = s.bench_event(&ev).expect("the typing is answered");
    settle(s, out)
}

fn created(patches: &[Patch], tag: &str) -> Vec<u32> {
    patches
        .iter()
        .filter_map(|p| match p {
            Patch::Create { id, tag: t, .. } if t == tag => Some(*id),
            _ => None,
        })
        .collect()
}

/// The ids of the elements given `title`, in order.
fn titled(patches: &[Patch], title: &str) -> Vec<u32> {
    patches
        .iter()
        .filter_map(|p| match p {
            Patch::Attr { id, name, value } if name == "title" && value == title => Some(*id),
            _ => None,
        })
        .collect()
}

fn texts(patches: &[Patch]) -> String {
    patches
        .iter()
        .filter_map(|p| match p {
            Patch::Text { text, .. } | Patch::TextNode { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The page, opened and drawn: the patches of its first draw.
fn opened_page() -> (SessionRun, Vec<Patch>) {
    let mut s = SessionRun::new();
    let a = s.take(&playground_job(1), None);
    assert!(a.report.diags.is_empty(), "{:?}", a.report.diags);
    let first = s.show(0);
    (s, first)
}

#[test]
fn typing_in_the_source_box_parses_again_at_every_keystroke_and_says_where_it_failed() {
    // COMPLETE 6, 11: every keystroke reparses; an error says where, and the source map marks the place
    let (mut s, first) = opened_page();
    let boxes = created(&first, "textarea");
    assert_eq!(boxes.len(), 2, "the grammar box and the source box");
    let out = type_into(&mut s, boxes[1], "1 + * 2");
    let typed = texts(&out);
    assert!(!out.is_empty(), "no patches at all");
    assert!(typed.contains("error at 1:5"), "{typed}");
    assert!(typed.contains("found '*'"), "{typed}");
    let healed = texts(&type_into(&mut s, boxes[1], "1 + 2"));
    assert!(healed.contains("parses"), "{healed}");
}

#[test]
fn typing_in_the_grammar_box_takes_effect_at_once_and_a_bad_grammar_leaves_the_page_working() {
    // COMPLETE 5, 7
    let (mut s, first) = opened_page();
    let boxes = created(&first, "textarea");
    let broken = texts(&type_into(&mut s, boxes[0], "Program = Missing"));
    assert!(broken.contains("the rule 'Missing' is not defined"), "{broken}");
    assert!(broken.contains("the grammar is not usable"), "{broken}");
    let mended = texts(&type_into(&mut s, boxes[0], "Program = [0-9]+ !."));
    assert!(
        mended.contains("usable") && mended.contains("expected [0-9]; found 'l'"),
        "{mended}"
    );
    let digits = texts(&type_into(&mut s, boxes[1], "2024"));
    assert!(digits.contains("parses, 1 nodes"), "{digits}");
    // a rule nothing uses is a warning, not an error
    let warned = texts(&type_into(&mut s, boxes[0], "Program = [0-9]+ !.\nSpare = \"x\""));
    assert!(
        warned.contains("usable, 1 warning") && warned.contains("the rule 'Spare' is never used"),
        "{warned}"
    );
}

#[test]
fn a_click_on_a_tree_row_marks_the_source_it_covers_and_a_starter_restores_the_text() {
    // COMPLETE 3, 9
    let (mut s, first) = opened_page();
    let rows = titled(&first, "mark this node's source");
    assert!(rows.len() > 5, "{} rows", rows.len());
    let marked = texts(&click(&mut s, rows[1]));
    assert!(
        marked.contains("Stmt: characters 0 to 15 (15 long), line 1, columns 1 to 16, 1 child"),
        "{marked}"
    );
    assert!(marked.contains("\"let rate = 0.07\""), "{marked}");
    // an edit, then the same example again: the text is the example's
    let boxes = created(&first, "textarea");
    type_into(&mut s, boxes[1], "totally different");
    let buttons = created(&first, "button");
    let back = click(&mut s, buttons[6]);
    let restored = value_props(&back);
    assert!(
        restored.iter().any(|v| v.starts_with("let rate = 0.07")),
        "the example's source is back: {restored:?}"
    );
}

#[test]
fn a_click_on_a_language_loads_its_grammar_and_its_first_example() {
    // COMPLETE 1, 20
    let (mut s, first) = opened_page();
    let buttons = created(&first, "button");
    let rows = titled(&first, "mark this node's source");
    click(&mut s, rows[1]);
    let lisp = click(&mut s, buttons[1]);
    let values = value_props(&lisp);
    assert!(values.iter().any(|v| v.starts_with("# A Lisp")), "{values:?}");
    assert!(values.iter().any(|v| v.starts_with("; the factorial")), "{values:?}");
    let said = texts(&lisp);
    assert!(said.contains("=> 3628800"), "the factorial's value: {said}");
    assert!(
        !said.contains("Stmt: characters"),
        "the chosen node is gone with the old tree"
    );
}

#[test]
fn the_export_action_is_a_button_of_the_run_pane_and_saves_the_language_grammar_and_source_as_one_json_file() {
    // COMPLETE 21: the part's `export` action, offered by the workbench page's Run pane as a button
    use wb_abi::Request;
    let (mut s, _) = opened_page();
    s.pane_patches();
    assert!(
        s.package_markup().contains("Export the grammar and source"),
        "{}",
        s.package_markup()
    );
    let node = s.action_node(0, false).expect("the export button");
    assert!(s.pane_event(&pointer(event::ACTIVATE, node)).is_some());
    let mut slices = 0;
    while s.has_more() {
        s.continue_work();
        s.pane_patches();
        slices += 1;
        assert!(slices < 4000, "the action ends");
    }
    let mut files: Vec<(String, Vec<u8>)> = s
        .take_routing()
        .into_iter()
        .filter_map(|r| match r {
            Request::Download { name, bytes, .. } => Some((name, bytes)),
            _ => None,
        })
        .collect();
    assert_eq!(files.len(), 1, "one file offered");
    let (name, bytes) = files.remove(0);
    assert_eq!(name, "calc-playground.json");
    let doc = parse(&String::from_utf8(bytes).expect("UTF-8")).expect("the file is JSON");
    assert_eq!(doc.get("language").and_then(Value::as_str), Some("calc"));
    assert!(
        doc.get("grammar")
            .and_then(Value::as_str)
            .is_some_and(|g| g.contains("Program"))
    );
    assert!(
        doc.get("source")
            .and_then(Value::as_str)
            .is_some_and(|g| g.contains("let rate = 0.07"))
    );
}

// ---- COMPLETE 23: the page checks clean ----

/// A single Program's page of the playground, on example `example` of language `language`.
fn live_of(language: &str, example: usize) -> wb_core::live::Live {
    let text =
        format!("bench 1\nuse langplay {{ Play }}\npub let play = Play().language({language}).example({example})\n");
    wb_core::live::Live::open_in(ENTRY_PATH, &text, sources())
        .unwrap_or_else(|e| panic!("opens: {e}"))
        .expect("has views")
}

/// Every view of the first `per_language` examples of each language, drawn and checked; returns how many views it drew.
fn the_views_of_the_first_examples_pass_the_render_check(per_language: usize) -> usize {
    let catalog =
        parse(&fs::read_to_string(Path::new(ROOT).join("packages/langplay/data/languages.json")).expect("catalog"))
            .expect("JSON");
    let languages = catalog.get("languages").and_then(Value::as_array).expect("languages");
    let mut drawn = 0;
    for l in languages {
        let id = l.get("id").and_then(Value::as_str).expect("id");
        let count = l.get("samples").and_then(Value::as_array).expect("samples").len();
        for example in 0..count.min(per_language) {
            let mut live = live_of(id, example);
            let names: Vec<String> = live.views().iter().map(|v| v.name.clone()).collect();
            assert!(names.len() >= 9, "{names:?}");
            for (at, view) in names.iter().enumerate() {
                let patches = live.show(at);
                assert!(!patches.is_empty(), "{id} {example}: {view} draws nothing");
                if view == "help" {
                    // COMPLETE 4: the notation, the silent-rule convention and the limits, in the page
                    let said = texts(&patches);
                    for part in ["Name = expr", "a / b", "Silent rules.", "Limits.", "steps"] {
                        assert!(said.contains(part), "the help says {part:?}: {said}");
                    }
                }
                drawn += 1;
            }
            let found: Vec<String> = live
                .findings()
                .iter()
                .map(|f| format!("{} {}", f.code, f.message))
                .collect();
            assert!(found.is_empty(), "{id} {example}: {found:?}");
        }
    }
    drawn
}

/// The fast suite's sample of the sweep below: the first example of each language.
#[test]
fn the_views_of_each_languages_first_example_pass_the_render_check() {
    assert!(the_views_of_the_first_examples_pass_the_render_check(1) >= 10);
}

#[test]
#[ignore = "prerelease"]
fn every_view_of_every_starter_and_example_passes_the_render_check() {
    assert_eq!(
        the_views_of_the_first_examples_pass_the_render_check(usize::MAX),
        37 * 10,
        "the nine views and the generated controls, of each of the 37 examples"
    );
}
