//! The in-page agent over the real session: a request through a stand-in `sample` edits a Bench workbench as one undo
//! step, is undone by request, and keeps the retired JS agent module's invariants that still apply (wb-agent's README lists them).

use wb_abi::Request;
use wb_agent::{Done, Phase};
use wb_core::Session;

const DOC: &str = "bench 1\nlet gain: int = 1\nfn one() -> int { return gain }\n";

fn units(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn text_of(s: &Session) -> String {
    String::from_utf16(&s.text_units()).expect("text")
}

fn opened() -> Session {
    let mut s = Session::new();
    s.init();
    s.load("a.bench", &units(DOC), 0.0);
    s.agent_enable(true, 0.0);
    s
}

/// The `sample` call the frame asks for: its id, prompt and tool.
fn sample_of(f: &wb_abi::Frame) -> (u32, String, String) {
    f.requests
        .iter()
        .find_map(|r| match r {
            Request::Sample { id, prompt, tool } => Some((*id, prompt.clone(), tool.clone())),
            _ => None,
        })
        .expect("a sample request")
}

fn answered(text: &str) -> Done {
    Done::Answered {
        text: text.into(),
        truncated: false,
    }
}

#[test]
fn the_feature_waits_for_sample_and_an_open_file() {
    let mut s = Session::new();
    s.init();
    s.load("a.bench", &units(DOC), 0.0);
    assert!(!s.agent_state().shown, "sample has not resolved");
    s.agent_enable(true, 0.0);
    let st = s.agent_state();
    assert!(st.shown && st.can_ask);
}

#[test]
fn asking_sends_the_prompt_and_the_one_tool() {
    let mut s = opened();
    let f = s.agent_ask("make the gain 3", 1.0);
    let (id, prompt, tool) = sample_of(&f);
    assert!(prompt.contains("make the gain 3"));
    assert!(prompt.contains("let gain: int = 1"), "the file in force");
    assert!(prompt.contains("`edit(find, replace)`"), "the verbs");
    assert!(prompt.len() <= wb_agent::MAX_PROMPT_BYTES);
    assert!(tool.contains("\"name\":\"wb\""));
    let q = s.agent_state().request.unwrap();
    assert_eq!((q.id, q.phase), (id, Phase::Running));
    assert!(!s.agent_state().can_ask, "one request at a time");
}

#[test]
fn the_prompt_carries_a_workbenchs_packages_as_data() {
    use wb_core::texts::{Doc, Open, PackageDoc};
    let mut s = Session::new();
    s.init();
    s.load_texts(
        Open {
            book: Vec::new(),
            program: Some(("a.bench".into(), DOC.into())),
            packages: vec![PackageDoc {
                label: "extras".into(),
                files: vec![Doc {
                    path: "extras.bench".into(),
                    bytes: b"pub let marker_word = 1\n".to_vec(),
                }],
            }],
        },
        0.0,
    );
    s.agent_enable(true, 0.0);
    let (_, prompt, _) = sample_of(&s.agent_ask("go", 1.0));
    assert!(prompt.contains("## Package extras"));
    assert!(prompt.contains("marker_word"));
}

#[test]
fn a_requests_edits_are_one_undo_step_and_the_box_is_told() {
    let mut s = opened();
    let (id, _, _) = sample_of(&s.agent_ask("go", 1.0));
    let (f1, r1) = s.agent_tool(id, "return edit(\"gain: int = 1\", \"gain: int = 2\")", 2.0);
    assert!(r1.contains("ok") || r1.contains("applied"), "{r1}");
    let step = f1.edit.expect("the editor applies the change");
    assert!(!step.text.is_empty());
    assert_eq!(f1.undo_depth, 1);
    let (f2, r2) = s.agent_tool(id, "return edit(\"return gain\", \"return gain * 2\")", 3.0);
    assert!(r2.contains("ok") || r2.contains("applied"), "{r2}");
    assert_eq!(f2.undo_depth, 1, "the second write folds into the request's step");
    assert_eq!(
        text_of(&s),
        "bench 1\nlet gain: int = 2\nfn one() -> int { return gain * 2 }\n"
    );
    s.agent_done(id, answered("done"), 4.0);
    // the person's Cmd+Z takes the whole request back
    let back = s.undo(5.0).unwrap();
    assert!(back.edit.is_some());
    assert_eq!(text_of(&s), DOC);
}

#[test]
fn a_request_is_undone_by_request_and_only_while_it_is_the_newest() {
    let mut s = opened();
    let (id, _, _) = sample_of(&s.agent_ask("go", 1.0));
    s.agent_tool(id, "return edit(\"gain: int = 1\", \"gain: int = 5\")", 2.0);
    s.agent_done(id, answered("ok"), 3.0);
    assert!(s.agent_state().request.unwrap().can_undo);
    // the person types: the request's step is no longer the newest
    let at = text_of(&s).len();
    s.edit(at, at, &units("\n"), 4.0).unwrap();
    let f = s.agent_undo(5.0);
    assert!(f.edit.is_none(), "nothing was undone");
    let q = s.agent_state().request.unwrap();
    assert!(!q.undone);
    assert!(q.undo_why.unwrap().contains("since"));
    // the person takes their own step back; now the request's undo works
    s.undo(6.0).unwrap();
    let f = s.agent_undo(7.0);
    assert!(f.edit.is_some());
    assert_eq!(text_of(&s), DOC);
    assert!(s.agent_state().request.unwrap().undone);
}

#[test]
fn a_text_that_does_not_build_changes_nothing() {
    let mut s = opened();
    let (id, _, _) = sample_of(&s.agent_ask("go", 1.0));
    let (f, r) = s.agent_tool(id, "return edit(\"fn one() -> int\", \"fn one() -> nonesuch\")", 2.0);
    assert!(r.contains("changed nothing"), "{r}");
    assert!(f.edit.is_none());
    assert_eq!(text_of(&s), DOC);
    assert_eq!(f.undo_depth, 0, "no history step");
    assert_eq!(s.agent_state().request.unwrap().applied, 0);
}

#[test]
fn reading_verbs_answer_rows_from_the_same_commands_the_cli_has() {
    let mut s = opened();
    let (id, _, _) = sample_of(&s.agent_ask("go", 1.0));
    let (_, src) = s.agent_tool(id, "return source()", 2.0);
    assert_eq!(src, DOC);
    let (_, built) = s.agent_tool(id, "return build()", 2.0);
    assert!(built.contains("built a.bench"), "{built}");
    // run() is retired: a function of the file is called directly, with Bench values
    let (_, ran) = s.agent_tool(id, "return \"{one()}\"", 2.0);
    assert_eq!(ran, "1", "{ran}");
    let (_, rep) = s.agent_tool(id, "return report()", 2.0);
    assert!(rep.contains("a.bench"), "{rep}");
}

#[test]
fn nothing_is_written_once_the_request_is_stopped_or_over() {
    let mut s = opened();
    let (id, _, _) = sample_of(&s.agent_ask("go", 1.0));
    let f = s.agent_stop(2.0);
    assert!(
        f.requests
            .iter()
            .any(|r| matches!(r, Request::SampleAbort { id: i } if *i == id))
    );
    let (_, r) = s.agent_tool(id, "return edit(\"gain: int = 1\", \"gain: int = 9\")", 3.0);
    assert!(r.contains("stopped"), "{r}");
    assert_eq!(text_of(&s), DOC);
    s.agent_failed(id, Some("cancelled"), None, None, 4.0);
    assert_eq!(s.agent_state().request.unwrap().phase, Phase::Stopped);
    let (_, late) = s.agent_tool(id, "return edit(\"gain: int = 1\", \"gain: int = 9\")", 5.0);
    assert!(late.contains("over") || late.contains("stopped"), "{late}");
    assert_eq!(text_of(&s), DOC);
}

#[test]
fn opening_another_workbench_aborts_and_drops_the_request() {
    let mut s = opened();
    let (id, _, _) = sample_of(&s.agent_ask("go", 1.0));
    let f = s.load("b.bench", &units(DOC), 2.0);
    assert!(
        f.requests
            .iter()
            .any(|r| matches!(r, Request::SampleAbort { id: i } if *i == id))
    );
    assert!(s.agent_state().request.is_none());
    let (_, r) = s.agent_tool(id, "return edit(\"gain: int = 1\", \"gain: int = 9\")", 3.0);
    assert!(r.contains("over") || r.contains("stopped"), "{r}");
    assert_eq!(text_of(&s), DOC);
}

#[test]
fn an_error_that_hides_the_feature_keeps_a_request_that_changed_the_text() {
    let mut s = opened();
    let (id, _, _) = sample_of(&s.agent_ask("go", 1.0));
    s.agent_tool(id, "return edit(\"gain: int = 1\", \"gain: int = 5\")", 2.0);
    s.agent_failed(id, Some("not_granted"), None, None, 3.0);
    let st = s.agent_state();
    assert!(st.gone && st.shown && !st.can_ask);
    assert!(st.request.unwrap().can_undo);
}

#[test]
fn the_ask_view_is_drawn_and_its_buttons_work() {
    let mut s = opened();
    assert!(s.pane_node("ask").is_some(), "the Ask button");
    // typing the words, then clicking Ask
    let words = s.pane_node("ask_words").expect("the box");
    let ev = wb_abi::Event {
        node: words,
        target: words,
        kind: wb_abi::schema::event::INPUT,
        mods: 0,
        pointer: 0,
        x: 0.0,
        y: 0.0,
        box_w: 0.0,
        box_h: 0.0,
        value: "make it two".into(),
        under: Vec::new(),
    };
    s.chrome_event(&ev, 1.0);
    let ask = s.pane_node("ask").unwrap();
    let f = s.event(ask, wb_abi::schema::event::CLICK, 0, 2.0);
    let (_, prompt, _) = sample_of(&f);
    assert!(prompt.contains("make it two"));
    assert!(s.pane_node("ask_stop").is_some());
}

fn activate(node: u32, value: &str) -> wb_abi::Event {
    wb_abi::Event {
        node,
        target: node,
        kind: wb_abi::schema::event::ACTIVATE,
        mods: 0,
        pointer: 0,
        x: 0.0,
        y: 0.0,
        box_w: 0.0,
        box_h: 0.0,
        value: value.into(),
        under: Vec::new(),
    }
}

/// The text a frame's patches write.
fn written(f: &wb_abi::Frame) -> Vec<String> {
    f.patches
        .iter()
        .filter_map(|p| match p {
            wb_abi::Patch::Text { text, .. } | wb_abi::Patch::TextNode { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

/// Whether a frame patches the attribute `name` to `value` onto some node.
fn sets_attr(f: &wb_abi::Frame, name: &str, value: &str) -> bool {
    f.patches
        .iter()
        .any(|p| matches!(p, wb_abi::Patch::Attr { name: n, value: v, .. } if n == name && v == value))
}

#[test]
fn the_box_carries_the_submit_mark_and_an_activate_with_words_asks() {
    let mut s = Session::new();
    s.init();
    s.load("a.bench", &units(DOC), 0.0);
    let shown = s.agent_enable(true, 0.0);
    assert!(sets_attr(&shown, "data-wb-enter", "submit"), "the box carries the mark");
    assert!(
        sets_attr(&shown, "data-wb-scroll", "end"),
        "the transcript is kept at its end"
    );
    let words = s.pane_node("ask_words").expect("the box");
    let f = s.chrome_event(&activate(words, "make it three"), 1.0).expect("a frame");
    let (_, prompt, _) = sample_of(&f);
    assert!(prompt.contains("make it three"));
    assert!(s.pane_node("ask_stop").is_some(), "a request runs");
    // while one runs the box does nothing
    let again = s.chrome_event(&activate(words, "and again"), 2.0);
    assert!(again.is_none_or(|f| !f.requests.iter().any(|r| matches!(r, Request::Sample { .. }))));
    assert!(s.agent_state().request.unwrap().words.contains("three"));
}

#[test]
fn a_request_empties_the_box_by_changing_its_clear_mark() {
    let mut s = Session::new();
    s.init();
    s.load("a.bench", &units(DOC), 0.0);
    let shown = s.agent_enable(true, 0.0);
    assert!(
        sets_attr(&shown, "data-wb-clear", "0"),
        "the first value empties nothing"
    );
    let words = s.pane_node("ask_words").expect("the box");
    // by Return
    let f = s.chrome_event(&activate(words, "one"), 1.0).expect("a frame");
    assert!(sets_attr(&f, "data-wb-clear", "1"));
    let (id, _, _) = sample_of(&f);
    s.agent_done(
        id,
        wb_agent::Done::Answered {
            text: "ok".into(),
            truncated: false,
        },
        2.0,
    );
    // by the button
    let mut typed = activate(words, "two");
    typed.kind = wb_abi::schema::event::INPUT;
    s.chrome_event(&typed, 2.5);
    let ask = s.pane_node("ask").unwrap();
    let f = s.event(ask, wb_abi::schema::event::CLICK, 0, 3.0);
    assert!(sets_attr(&f, "data-wb-clear", "2"));
}

#[test]
fn each_update_of_the_answer_patches_the_shown_answer() {
    let mut s = opened();
    let f = s.agent_ask("hi", 1.0);
    let (id, _, _) = sample_of(&f);
    let a = s.agent_text(id, "Hel", 2.0);
    assert!(written(&a).iter().any(|t| t == "Hel"), "{:?}", written(&a));
    let b = s.agent_text(id, "Hello", 3.0);
    assert!(written(&b).iter().any(|t| t == "Hello"), "{:?}", written(&b));
}

#[test]
fn the_ask_pane_is_in_the_dock_beside_run_only_while_the_page_has_sample() {
    let mut s = Session::new();
    s.init();
    s.load("a.bench", &units(DOC), 0.0);
    assert!(
        !s.dock().layout().open_views().contains(&wb_core::page::PANE_ASK),
        "no sample, no pane"
    );
    assert!(s.dock().panes().iter().all(|p| p.id != wb_core::page::PANE_ASK));
    s.agent_enable(true, 0.0);
    let ask = s
        .dock()
        .panes()
        .iter()
        .find(|p| p.id == wb_core::page::PANE_ASK)
        .expect("a pane");
    assert_eq!((ask.title.as_str(), ask.host), ("Ask", wb_core::page::ASK_HOST));
    let l = s.dock().layout();
    let tile = |p| l.tile_of(p).map(|t| t.id);
    assert!(tile(wb_core::page::PANE_ASK).is_some());
    assert_eq!(
        tile(wb_core::page::PANE_ASK),
        tile(wb_core::page::PANE_RUN),
        "beside Run"
    );
    s.agent_enable(false, 0.0);
    assert!(
        s.dock()
            .layout()
            .open_views()
            .iter()
            .all(|&p| p != wb_core::page::PANE_ASK)
    );
}

const CAMERA: &str = include_str!("../../../bench-check/tests/fixtures/workbench/camera/camera.bench");
const LENSBENCH: &str =
    include_str!("../../../../scripts/bench-wb-dogfood/kits/camera/packages/lensbench/lensbench.bench");
const SCENE: &str = include_str!("../../../../scripts/bench-wb-dogfood/kits/camera/packages/scene/scene.bench");
const LENSBENCH_MANIFEST: &str =
    include_str!("../../../../scripts/bench-wb-dogfood/kits/camera/packages/lensbench/wb-package.json");
const SCENE_MANIFEST: &str =
    include_str!("../../../../scripts/bench-wb-dogfood/kits/camera/packages/scene/wb-package.json");

/// A workbench file of two packages, the Program the agent edits.
pub(super) fn camera() -> Session {
    use wb_core::texts::{Doc, Open, PackageDoc};
    let package = |label: &str, text: &str, manifest: &str| PackageDoc {
        label: label.into(),
        files: vec![
            Doc {
                path: format!("{label}.bench"),
                bytes: text.as_bytes().to_vec(),
            },
            Doc {
                path: "wb-package.json".into(),
                bytes: manifest.as_bytes().to_vec(),
            },
        ],
    };
    let mut s = Session::new();
    s.init();
    s.load_texts(
        Open {
            book: Vec::new(),
            program: Some(("camera.bench".into(), CAMERA.into())),
            packages: vec![
                package("lensbench", LENSBENCH, LENSBENCH_MANIFEST),
                package("scene", SCENE, SCENE_MANIFEST),
            ],
        },
        0.0,
    );
    s.agent_enable(true, 0.0);
    s
}

#[test]
fn a_request_through_a_stand_in_sample_edits_a_bench_workbench_and_is_undone() {
    let mut s = camera();
    let (id, prompt, _) = sample_of(&s.agent_ask("open the lens up to f/1.4", 1.0));
    assert!(prompt.len() < wb_agent::MAX_PROMPT_BYTES, "{} bytes", prompt.len());
    assert!(prompt.contains("fnumber"), "the file in force");
    // the stand-in model: look, change one param, check, answer
    let (_, rows) = s.agent_tool(id, "check", 2.0);
    assert!(rows.contains("camera.bench"), "{rows}");
    let (f, r) = s.agent_tool(
        id,
        "return edit(\"param(2.0, in: 0.7...22.0)\", \"param(1.4, in: 0.7...22.0)\")",
        3.0,
    );
    assert!(r.starts_with("ok"), "{r}");
    assert!(f.edit.is_some());
    assert!(text_of(&s).contains("param(1.4, in: 0.7...22.0)"));
    let (_, again) = s.agent_tool(id, "check", 4.0);
    assert!(!again.contains("error"), "{again}");
    s.agent_text(id, "Opened the lens to f/1.4.", 5.0);
    s.agent_done(id, answered("Opened the lens to f/1.4."), 6.0);
    let q = s.agent_state().request.unwrap();
    assert_eq!(
        (q.phase, q.applied, q.answer.as_str()),
        (Phase::Done, 1, "Opened the lens to f/1.4.")
    );
    s.agent_undo(7.0);
    assert_eq!(text_of(&s), CAMERA);
    assert!(s.agent_state().request.unwrap().undone);
}

#[test]
fn a_stored_arrangement_made_before_the_ask_pane_still_opens_and_gains_it_beside_run() {
    use wb_abi::schema::store_status;
    use wb_core::page::{PANE_ASK, PANE_DEBUGGER, PANE_DIAGNOSTICS, PANE_EDITOR, PANE_RUN, PANE_TIMELINE};
    let mut s = Session::new();
    let f = s.init();
    let tag = f
        .requests
        .iter()
        .find_map(|r| match r {
            Request::StorageGet { tag, .. } => Some(*tag),
            _ => None,
        })
        .expect("a read");
    // a person's arrangement from before the pane: the Timeline closed, Run kept in the findings' tile
    let known = [PANE_EDITOR, PANE_RUN, PANE_DIAGNOSTICS, PANE_TIMELINE, PANE_DEBUGGER];
    let saved = s
        .dock()
        .layout()
        .close_view(PANE_TIMELINE, &known)
        .move_view(
            PANE_RUN,
            s.dock().layout().tile_of(PANE_DIAGNOSTICS).expect("tile").id,
            None,
            &known,
        )
        .serialize();
    s.stored(tag, store_status::FOUND, saved.as_bytes(), 0.0)
        .expect("a frame");
    s.agent_enable(true, 0.0);
    let l = s.dock().layout();
    let tile = |p| l.tile_of(p).map(|t| t.id);
    assert!(tile(PANE_ASK).is_some(), "the new pane is placed");
    assert_eq!(tile(PANE_ASK), tile(PANE_RUN), "beside Run, wherever the person put it");
    assert_ne!(tile(PANE_ASK), tile(PANE_EDITOR));
    assert!(
        !l.open_views().contains(&PANE_TIMELINE),
        "the person's closed pane stays closed"
    );
}

// Review probes (rev65ap).

#[test]
fn a_stop_the_host_answers_with_an_error_of_no_known_code_is_still_a_stop() {
    let mut s = opened();
    let (id, _, _) = sample_of(&s.agent_ask("go", 1.0));
    s.agent_stop(2.0);
    // a host that rejects an aborted call with a plain AbortError carries no `code`
    s.agent_failed(id, None, None, None, 3.0);
    let q = s.agent_state().request.unwrap();
    assert_eq!(
        q.phase,
        Phase::Stopped,
        "the person pressed Stop: not a connection failure"
    );
    assert!(q.notice.is_none(), "{:?}", q.notice);
}

#[test]
fn an_apply_of_text_read_before_the_person_typed_keeps_what_they_typed() {
    let mut s = opened();
    let (id, _, _) = sample_of(&s.agent_ask("go", 1.0));
    let (_, src) = s.agent_tool(id, "return source()", 2.0);
    // the person types a new line while the model thinks
    let at = text_of(&s).len();
    s.edit(at, at, &units("let typed: int = 7\n"), 3.0).unwrap();
    let stale = src.replace("gain: int = 1", "gain: int = 2");
    let code = format!(
        "return apply(\"{}\")",
        stale.replace('\n', "\\n").replace('{', "\\{").replace('}', "\\}")
    );
    s.agent_tool(id, &code, 4.0);
    assert!(
        text_of(&s).contains("let typed: int = 7"),
        "the person's typing was reverted: {}",
        text_of(&s)
    );
}
