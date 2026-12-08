//! The session end to end: what a page sees as frames while a document is opened, edited,
//! checked and run.

use wb_abi::schema::{event, mime, span_kind};
use wb_abi::{Frame, Patch, Request};
use wb_core::Session;

const DOC: &str = "bench 1\n\
/// two plain functions\n\
fn one() -> int { return 1 }\n\
fn pts() -> [vec2] { return [vec2(0.0, 0.0), vec2(1.0, 2.0)] }\n\
fn rows() -> [Row] { return [Row(name: \"a\", n: 1), Row(name: \"b\", n: 2)] }\n\
record Row { name: String, n: int }\n\
fn takes(x: int) -> int { return x }\n";

fn units(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn texts(f: &Frame) -> Vec<&str> {
    f.patches
        .iter()
        .filter_map(|p| match p {
            Patch::Text { text, .. } | Patch::TextNode { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

fn opened(doc: &str) -> (Session, Frame) {
    let mut s = Session::new();
    s.init();
    let f = s.load("a.bench", &units(doc), 0.0);
    (s, f)
}

fn timer_ms(f: &Frame) -> Option<u32> {
    f.requests.iter().find_map(|r| match r {
        Request::Timer { ms } => Some(*ms),
        _ => None,
    })
}

#[test]
fn init_builds_the_chrome_with_an_editor_and_listeners() {
    let mut s = Session::new();
    let f = s.init();
    assert!(f.patches.iter().any(|p| matches!(p, Patch::Editor { .. })));
    // the fixed chrome listens to nothing: every control is a node of a pane, made when the pane is first drawn
    assert!(
        !f.patches
            .iter()
            .any(|p| matches!(p, Patch::Listen { id, .. } if *id < wb_core::page::DOCK_PLACE.first))
    );
    let listens: Vec<u32> = f
        .patches
        .iter()
        .filter_map(|p| match p {
            Patch::Listen { event, .. } => Some(*event),
            _ => None,
        })
        .collect();
    assert!(listens.contains(&event::CHANGE) && listens.contains(&event::CLICK));
    assert!(
        f.requests
            .iter()
            .all(|r| matches!(r, Request::Keys { .. } | Request::StorageGet { .. })),
        "nothing is pending before a document but the key table and the dock's read of the saved arrangement"
    );
}

#[test]
fn load_gives_the_window_spans_the_picker_and_asks_for_a_timer() {
    let (_, f) = opened(DOC);
    assert_eq!(f.window.text.len(), DOC.len(), "the whole small file is in the window");
    assert_eq!(f.window.lo, 0);
    assert!(f.spans.iter().any(|s| s.kind == span_kind::KEYWORD));
    assert!(f.spans.iter().any(|s| s.kind == span_kind::DOC_COMMENT));
    assert!(f.diags.is_empty());
    // Only the functions that take no parameters are offered.
    let mut options: Vec<&str> = texts(&f)
        .into_iter()
        .filter(|t| ["one", "pts", "rows", "takes"].contains(t))
        .collect();
    options.sort();
    assert_eq!(options, vec!["one", "pts", "rows"]);
    assert_eq!(timer_ms(&f), Some(250));
    assert!(texts(&f).contains(&"checking..."));
}

#[test]
fn the_settled_tick_runs_the_first_function_and_shows_its_text() {
    let (mut s, _) = opened(DOC);
    assert!(
        s.tick(100.0).is_some_and(|f| texts(&f).is_empty()),
        "not due yet: no patches, the timer again"
    );
    let f = s.tick(300.0).expect("due");
    assert!(texts(&f).contains(&"1"), "{:?}", texts(&f));
    assert!(texts(&f).contains(&"ok"));
    assert_eq!(timer_ms(&f), None, "nothing is pending now");
    assert!(s.tick(400.0).is_none());
}

#[test]
fn choosing_a_function_runs_it_and_a_table_and_a_plot_are_drawn() {
    let (mut s, _) = opened(DOC);
    s.tick(300.0);
    // The picker's node id is fixed by the chrome (wb_core::page::PICKER).
    let f = s.event(s.pane_node("fn").unwrap(), event::CHANGE, 1, 400.0);
    assert!(
        f.patches
            .iter()
            .any(|p| matches!(p, Patch::Create { svg: true, tag, .. } if tag == "path")),
        "plot"
    );
    let f = s.event(s.pane_node("fn").unwrap(), event::CHANGE, 2, 500.0);
    assert!(
        texts(&f).contains(&"name") && texts(&f).contains(&"b"),
        "{:?}",
        texts(&f)
    );
}

#[test]
fn findings_show_in_the_frame_and_the_list_and_the_checker_adds_its_own() {
    let (mut s, f) = opened("bench 1\nfn one() -> int { return 1 }\nlet x = @\n");
    assert!(!f.diags.is_empty(), "the parser's findings are immediate");
    assert_eq!((f.diags[0].start, f.diags[0].end), (45, 46));
    assert!(
        texts(&f).contains(&"a.bench 3:9"),
        "the list says where: {:?}",
        texts(&f)
    );
    let f = s.tick(300.0).unwrap();
    assert!(texts(&f).contains(&"Fix the findings to run a function."));
    assert!(texts(&f).iter().any(|t| t.contains("finding")));
    let (_, g) = opened("bench 1\nfn one() -> int { return \"text\" }\n");
    assert!(g.diags.is_empty(), "a type error is not the parser's");
    let (mut s2, _) = opened("bench 1\nfn one() -> int { return \"text\" }\n");
    let f2 = s2.tick(300.0).unwrap();
    assert_eq!(f2.diags.len(), 1, "the checker's finding arrives with the settle");
    assert!(f2.diags[0].message.len() > 3);
}

#[test]
fn an_edit_is_applied_in_utf16_units_and_a_bad_range_is_refused() {
    let (mut s, _) = opened("bench 1\n// \u{1F600}\nfn one() -> int { return 1 }\n");
    assert!(s.edit(12, 12, &units("x"), 1.0).is_err(), "inside the emoji");
    let f = s.edit(8, 8, &units("// "), 1.0).unwrap();
    assert_eq!(
        f.text_len as usize,
        "bench 1\n// // \u{1F600}\nfn one() -> int { return 1 }\n"
            .encode_utf16()
            .count()
    );
    assert!(timer_ms(&f).is_some());
}

#[test]
fn undo_returns_the_step_and_loading_a_document_clears_the_history() {
    let (mut s, _) = opened("bench 1\n");
    for (i, c) in ["a", "b", "c"].iter().enumerate() {
        s.edit(8 + i, 8 + i, &units(c), i as f64).unwrap();
    }
    let f = s.undo(10.0).unwrap();
    let step = f.edit.expect("an undo carries its step");
    assert_eq!((step.start, step.del), (8, 3));
    assert_eq!(f.undo_depth, 0);
    assert_eq!(f.redo_depth, 1);
    let f = s.redo(11.0).unwrap();
    assert_eq!(f.edit.unwrap().text, units("abc"));
    // Replace the document: the old history must not apply to the new text.
    s.load("b.bench", &units("bench 1\nfn two() -> int { return 2 }\n"), 20.0);
    assert!(s.undo(21.0).is_none());
    assert!(s.redo(21.0).is_none());
}

#[test]
fn replace_text_finds_the_one_edit_and_a_composition_is_one_step() {
    let (mut s, _) = opened("bench 1\n");
    s.replace_text(&units("bench 1\nlet"), 11, 0.0);
    assert_eq!(s.text_units(), units("bench 1\nlet"));
    s.compose(true, 5000.0);
    s.replace_text(&units("bench 1\nlet k"), 13, 5001.0);
    s.replace_text(&units("bench 1\nlet \u{6f22}"), 13, 5002.0);
    let f = s.compose(false, 5003.0);
    assert_eq!(f.undo_depth, 2, "the let and the composition");
    assert_eq!(s.text_units(), units("bench 1\nlet \u{6f22}"));
}

#[test]
fn the_window_carries_only_the_lines_asked_for() {
    let doc = format!("bench 1\n{}", "let a = 1\n".repeat(500));
    let (mut s, _) = opened(&doc);
    let f = s.set_window(100, 110);
    assert_eq!((f.window.lo, f.window.hi), (100, 110));
    assert_eq!(f.window.text.len(), 100, "ten lines of ten units");
    assert_eq!(f.window.line_starts.len(), 11);
    assert_eq!(
        f.window.line_starts[0],
        8 + 99 * 10,
        "line 100 starts after the first line and 99 more"
    );
    assert!(
        f.spans
            .iter()
            .all(|sp| sp.start >= f.window.line_starts[0] && sp.end <= f.window.line_starts[10])
    );
    assert_eq!(f.nlines, 502);
    let f = s.set_window(900, 1000);
    assert_eq!(
        (f.window.lo, f.window.hi),
        (502, 502),
        "past the end is empty, not an error"
    );
}

#[test]
fn the_download_button_asks_for_the_wasm_and_bundle_answers_with_the_file() {
    let (mut s, _) = opened(DOC);
    let f = s.event(s.pane_node("download").unwrap(), event::CLICK, 0, 1.0);
    assert!(f.requests.contains(&Request::NeedWasm));
    let f = s.bundle(&[0, 97, 115, 109]);
    let Some(Request::Download {
        name, mime: m, bytes, ..
    }) = f.requests.iter().find(|r| matches!(r, Request::Download { .. }))
    else {
        panic!("no download")
    };
    assert_eq!((name.as_str(), *m), ("a.html", mime::HTML));
    let html = String::from_utf8(bytes.clone()).unwrap();
    assert!(
        html.contains("id=\"wb-wasm\" data-encoding=\"gzip\">H4sI"),
        "the wasm the page handed over, gzipped, as base64"
    );
    assert!(
        html.contains("fn one() -> int { return 1 }"),
        "the document as it is now"
    );
    assert_eq!(
        html,
        wb_bundle::build(
            &[0, 97, 115, 109],
            &[wb_bundle::Doc {
                name: "a.bench",
                text: DOC,
                package: None
            }],
            None
        )
    );
    assert!(
        html.contains("<title>a</title>"),
        "the page is titled by the file's stem"
    );
}

#[test]
fn a_panic_notice_shows_the_message_and_rides_in_the_frame() {
    let (mut s, _) = opened("bench 1\n");
    let f = s.panic_notice("boom at lib.rs:1");
    assert_eq!(f.panic.as_deref(), Some("boom at lib.rs:1"));
    assert!(
        texts(&f)
            .iter()
            .any(|t| t.contains("boom at lib.rs:1") && t.contains("Your text is kept"))
    );
}

#[test]
fn a_file_with_no_parameterless_function_says_so_instead_of_running() {
    let mut s = Session::new();
    assert!(
        texts(&s.init()).contains(&"no function without parameters"),
        "the empty picker says so from the start"
    );
    s.load(
        "a.bench",
        &units("bench 1\nfn takes(x: int) -> int { return x }\n"),
        0.0,
    );
    let f = s.tick(300.0).unwrap();
    assert!(
        texts(&f)
            .iter()
            .any(|t| t.contains("no function without parameters to run"))
    );
}

#[test]
fn a_stopped_notice_says_the_core_is_not_restarted_again_and_the_text_is_kept() {
    let (mut s, _) = opened("bench 1\n");
    let f = s.stopped_notice("boom at lib.rs:1");
    assert_eq!(f.panic.as_deref(), Some("boom at lib.rs:1"));
    let shown = texts(&f).join("|");
    assert!(shown.contains("boom at lib.rs:1") && shown.contains("keeps failing") && shown.contains("copy"));
    assert!(!shown.contains("was restarted"), "{shown}");
}

#[test]
fn the_first_frame_has_no_findings_for_the_empty_placeholder_document() {
    // before the page opens its document the session holds an empty `page.bench`; checking it
    // would show a false E005 until the (slow) first load replaces it (leaf K89DIy)
    let mut s = Session::new();
    let f = s.init();
    assert!(s.diagnostics().is_empty(), "{:?}", s.diagnostics());
    assert!(
        !texts(&f).iter().any(|t| t.contains("E005")),
        "the frame names the placeholder's E005"
    );
    // a document opened after it is still checked
    let g = s.load("a.bench", &units("fn one() -> int { return 1 }\n"), 0.0);
    assert!(s.diagnostics().iter().any(|d| d.code == "E005"));
    assert!(texts(&g).iter().any(|t| t.contains("E005")));
}
