//! A surface the GPU refuses, or a program the page could not build, is a finding of the live view (leaf 8xWEYJ).

use wb_abi::schema::{event, severity};
use wb_abi::{Event, GpuAnswer, GpuOutcome, Patch, Request};
use wb_core::live::Live;

const FIELDS: &str = include_str!("../../../../examples/fields-live/fields.bench");

fn open() -> Live {
    Live::open("fields.bench", FIELDS).expect("opens").expect("has views")
}

fn refused_text() -> String {
    let bad = FIELDS.replace(
        "  var d = uv * 150.0 - c\n",
        "  var d = uv * 150.0 - c\n  let wide: f64 = 1.5\n  if wide > 1.0 { d = d * 1.0 }\n",
    );
    assert_ne!(bad, FIELDS);
    bad
}

fn resize(node: u32) -> Event {
    Event {
        node,
        target: node,
        kind: event::RESIZE,
        mods: 0,
        pointer: 1,
        x: 0.0,
        y: 0.0,
        box_w: 400.0,
        box_h: 300.0,
        value: String::new(),
        under: vec![],
    }
}

fn canvas_of(patches: &[Patch]) -> u32 {
    patches
        .iter()
        .find_map(|p| match p {
            Patch::Create { id, tag, .. } | Patch::CreateBefore { id, tag, .. } if tag == "canvas" => Some(*id),
            _ => None,
        })
        .expect("a canvas")
}

#[test]
fn a_refused_surface_is_found_at_the_lambda_with_its_r_code() {
    let bad = refused_text();
    let live = Live::open("fields.bench", &bad).expect("opens").expect("has views");
    let f = live
        .findings()
        .iter()
        .find(|d| d.code == "R001")
        .expect("an R001 finding");
    assert_eq!(f.severity, severity::ERROR);
    assert!(f.end > f.start, "a range: {f:?}");
    assert!((f.end as usize) <= bad.len());
    // the good file says nothing of its surface
    assert!(open().findings().iter().all(|d| !d.code.starts_with('R')));
    // nor does the render check of a Program run alone, whose page draws its surface (W017 is the workbench's)
    assert!(open().findings().iter().all(|d| d.code != "W017"));
}

#[test]
fn a_program_the_page_could_not_build_becomes_a_finding_at_its_surface() {
    let mut live = open();
    let id = canvas_of(&live.show(0));
    live.event(&resize(id));
    let program = live
        .take_gpu()
        .iter()
        .find_map(|r| match r {
            Request::GpuProgram { id, .. } => Some(*id),
            _ => None,
        })
        .expect("a program");
    let before = live.findings().len();
    let failed = |tag| GpuAnswer {
        tag,
        outcome: GpuOutcome::CompileFailed("0:12: syntax error".into()),
    };
    live.gpu_answered(&failed(program));
    let f = &live.findings()[before..];
    assert_eq!(f.len(), 1, "{f:?}");
    assert_eq!(f[0].code, "WB002");
    assert!(f[0].message.contains("0:12: syntax error"), "{:?}", f[0]);
    assert!(f[0].end > f[0].start);
    // the same failure told twice is one finding; an answer for a program nobody drew, or a read's pixels, is none
    live.gpu_answered(&failed(program));
    live.gpu_answered(&failed(999));
    live.gpu_answered(&GpuAnswer {
        tag: program,
        outcome: GpuOutcome::Pixels {
            width: 0,
            height: 0,
            data: vec![],
        },
    });
    assert_eq!(live.findings().len(), before + 1);
}

#[test]
fn a_shader_refused_after_an_edit_draws_nothing_on_the_new_view() {
    let mut live = open();
    let id = canvas_of(&live.show(0));
    live.event(&resize(id));
    assert!(!live.take_gpu().is_empty(), "the good shader draws");
    // an edit is a new Live whose canvases are new elements: nothing of the old picture is asked for again
    let mut next = Live::open("fields.bench", &refused_text())
        .expect("opens")
        .expect("has views");
    let id = canvas_of(&next.show(0));
    next.event(&resize(id));
    let asked = next.take_gpu();
    assert!(asked.is_empty(), "{asked:?}");
}

#[test]
fn a_finding_the_page_learned_of_goes_out_once_as_a_slots_request() {
    let mut live = open();
    let id = canvas_of(&live.show(0));
    live.event(&resize(id));
    let program = live
        .take_gpu()
        .iter()
        .find_map(|r| match r {
            Request::GpuProgram { id, .. } => Some(*id),
            _ => None,
        })
        .expect("a program");
    assert!(live.take_late().is_none(), "nothing late before the page answers");
    let failed = GpuAnswer {
        tag: program,
        outcome: GpuOutcome::CompileFailed("0:12: syntax error".into()),
    };
    live.gpu_answered(&failed);
    let Some(Request::Slots { bytes }) = live.take_late() else {
        panic!("a late finding is a SLOTS request");
    };
    let slots = wb_abi::RunSlots::decode(&bytes).expect("slots");
    assert_eq!(slots.run.len(), 1, "{slots:?}");
    assert_eq!(slots.run[0].code, "WB002");
    assert!(slots.halted.is_empty() && slots.tests.is_empty());
    // once: the same failure told again is no news, and nothing is sent again
    assert!(live.take_late().is_none());
    live.gpu_answered(&failed);
    assert!(live.take_late().is_none());
}

/// The fields file with a second view that draws its own surface, so two canvases are on the page at once.
fn two_views() -> String {
    let at = FIELDS.rfind('}').expect("the ui's end");
    let other = "  /// Other\n  fn other(st: State, p: Field, v: View) -> Node @ picture {\n    return el(.svg, .(), [\n      surface((uv) => swirled(uv * 2.0, 1.0, vec2f(10.0, 10.0)), .(x: 0.0, y: 0.0, width: 1.0, height: 1.0)),\n    ])\n  }\n";
    format!("{}{}{}", &FIELDS[..at], other, &FIELDS[at..])
}

fn canvases_of(patches: &[Patch]) -> Vec<u32> {
    patches
        .iter()
        .filter_map(|p| match p {
            Patch::Create { id, tag, .. } | Patch::CreateBefore { id, tag, .. } if tag == "canvas" => Some(*id),
            _ => None,
        })
        .collect()
}

#[test]
fn a_program_another_view_drew_is_found_at_its_own_lambda() {
    let text = two_views();
    let mut live = Live::open("fields.bench", &text).expect("opens").expect("has views");
    let shown = live.show(0);
    let ids = canvases_of(&shown);
    assert_eq!(ids.len(), 2, "a canvas in each view: {ids:?}");
    for id in &ids {
        live.event(&resize(*id));
    }
    let asked = live.take_gpu();
    let programs: Vec<u32> = asked
        .iter()
        .filter_map(|r| match r {
            Request::GpuProgram { id, .. } => Some(*id),
            _ => None,
        })
        .collect();
    assert_eq!(programs.len(), 2, "two shaders: {asked:?}");
    let before = live.findings().len();
    for p in &programs {
        live.gpu_answered(&GpuAnswer {
            tag: *p,
            outcome: GpuOutcome::CompileFailed(format!("0:{p}: bad")),
        });
    }
    let found = &live.findings()[before..];
    assert_eq!(found.len(), 2, "{found:?}");
    let first = text.find("(uv) => swirled(uv, a, c)").expect("the first lambda");
    let second = text.find("(uv) => swirled(uv * 2.0").expect("the second lambda");
    let starts: Vec<usize> = found.iter().map(|f| f.start as usize).collect();
    assert!(found.iter().all(|f| f.end > f.start), "a range each: {found:?}");
    assert!(
        starts.contains(&first) && starts.contains(&second),
        "{starts:?} vs {first}, {second}"
    );
}

#[test]
fn a_render_of_every_view_does_not_send_the_other_views_draws_again() {
    let mut live = Live::open("fields.bench", &two_views())
        .expect("opens")
        .expect("has views");
    let shown = live.show(0);
    for id in &canvases_of(&shown) {
        live.event(&resize(*id));
    }
    assert_eq!(live.take_gpu().len(), 4, "two programs and two draws");
    // a slider of the first view moves: every view renders again, and only the first view's picture is drawn again
    let slider = shown
        .iter()
        .find_map(|p| match p {
            Patch::Listen { id, event: e } if *e == event::INPUT => Some(*id),
            _ => None,
        })
        .expect("a slider");
    let mut input = resize(slider);
    input.kind = event::INPUT;
    input.value = "5.5".into();
    live.event(&input);
    live.tick();
    let again = live.take_gpu();
    let draws: Vec<u32> = again
        .iter()
        .filter_map(|r| match r {
            Request::GpuDraw { node, .. } => Some(*node),
            _ => None,
        })
        .collect();
    assert_eq!(draws.len(), 1, "only the moved picture: {again:?}");
}
