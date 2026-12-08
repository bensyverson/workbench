//! `[control.shows]` over Lens Bench (leaf Mgvthk): the Controls pane's Image plane box shows the state's offset, so
//! the Best focus button, which moves the offset in the state and no Control's record, moves the box too.

use super::lens_bench_fixture::{WORKBENCH, run_files};
use wb_abi::schema::event;
use wb_abi::{Event, MeasureAnswer, MeasureJob, Patch, Request};
use wb_core::live_bench::LiveBench;

fn pointer(kind: u32, node: u32) -> Event {
    Event {
        node,
        target: node,
        kind,
        mods: 0,
        pointer: 1,
        x: 5.0,
        y: 5.0,
        box_w: 1000.0,
        box_h: 1000.0,
        value: String::new(),
        under: vec![],
    }
}

fn drain(b: &mut LiveBench) -> Vec<Patch> {
    let mut drawn = Vec::new();
    for _ in 0..40 {
        let Some(Request::Measure { bytes, .. }) = b.take_request() else {
            break;
        };
        let job = MeasureJob::decode(&bytes).expect("a job");
        let answer = MeasureAnswer {
            job: job.job,
            widths: job.asks.iter().map(|a| a.text.chars().count() as f32 * 5.5).collect(),
        };
        drawn.extend(b.measured(&answer.encode()).expect("a readable answer"));
    }
    drawn
}

/// The node of the button whose label is `label` on the Controls form.
fn button(drawn: &[Patch], label: &str) -> u32 {
    let parent_of = |id: u32| {
        drawn.iter().find_map(|p| match p {
            Patch::Create { id: i, parent, .. }
            | Patch::CreateBefore { id: i, parent, .. }
            | Patch::TextNode { id: i, parent, .. }
                if *i == id =>
            {
                Some(*parent)
            }
            _ => None,
        })
    };
    let listens = |id: u32| {
        drawn
            .iter()
            .any(|p| matches!(p, Patch::Listen { id: i, event: e } if *i == id && *e == event::POINTER_DOWN))
    };
    let mut at = drawn
        .iter()
        .filter_map(|p| match p {
            Patch::TextNode { id, text, .. } if text == label => Some(*id),
            _ => None,
        })
        .next_back()
        .expect("the button's label");
    while !listens(at) {
        at = parent_of(at).expect("a button above the label");
    }
    at
}

/// The values the patches set on number inputs and range sliders, in order.
fn values(patches: &[Patch]) -> Vec<String> {
    patches
        .iter()
        .filter_map(|p| match p {
            Patch::Prop { name, value, .. } if name == "value" => Some(value.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn best_focus_moves_the_controls_image_plane_box_with_the_state() {
    let mut b = LiveBench::open("lens-bench.bench", WORKBENCH, &run_files())
        .expect("composes")
        .expect("holds a workbench");
    let mut drawn = b.show();
    drawn.extend(drain(&mut b));
    assert!(
        !values(&drawn).iter().any(|v| v.starts_with("0.2199")),
        "the offset starts at the paraxial focus: {:?}",
        values(&drawn)
    );
    let go = button(&drawn, "Best focus");
    let mut after = b.event(&pointer(event::POINTER_DOWN, go));
    after.extend(b.event(&pointer(event::POINTER_UP, go)));
    after.extend(b.frame(0.016));
    after.extend(drain(&mut b));
    assert!(
        values(&after).iter().any(|v| v.starts_with("0.2199")),
        "the Image plane box and its slider show the best focus, 0.22 mm: {:?}",
        values(&after)
    );
}

/// The MTF range Control declares `curve: .log` over 20...400 lp/mm with a step of 5: its on-screen slider travels 0 to
/// 1000 along the curve, and half way plays the geometric mean (89.4) rounded to the step, 90.
#[test]
fn the_mtf_range_slider_moves_on_its_log_curve() {
    let mut b = LiveBench::open("lens-bench.bench", WORKBENCH, &run_files())
        .expect("composes")
        .expect("holds a workbench");
    let mut drawn = b.show();
    drawn.extend(drain(&mut b));
    // the page's own sliders (a param's) are marked `data-slider`; the form's are not
    let is_param = |id: u32| {
        drawn
            .iter()
            .any(|p| matches!(p, Patch::Attr { id: i, name, .. } if *i == id && name == "data-slider"))
    };
    let slider = drawn
        .iter()
        .find_map(|p| match p {
            Patch::Attr { id, name, value } if name == "max" && value == "1000" && !is_param(*id) => Some(*id),
            _ => None,
        })
        .expect("a slider of the form whose travel is the curve's 0 to 1000");
    let mut ev = pointer(event::CHANGE_VALUE, slider);
    ev.value = "500".into();
    let mut after = b.event(&ev);
    after.extend(b.frame(0.016));
    after.extend(drain(&mut b));
    assert!(values(&after).iter().any(|v| v == "90"), "{:?}", values(&after));
}
