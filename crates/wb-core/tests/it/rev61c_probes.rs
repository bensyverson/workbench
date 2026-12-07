//! rev61c's probes of the live page around the surface node (5dcf4ef5).

use wb_abi::schema::event;
use wb_abi::{Event, Patch, Request};
use wb_core::live::Live;

const FIELDS: &str = include_str!("../../../../examples/fields-live/fields.bench");

fn open() -> Live {
    Live::open("fields.bench", FIELDS).expect("opens").expect("has views")
}

fn ev(node: u32, kind: u32, value: &str, size: (f32, f32)) -> Event {
    Event {
        node,
        target: node,
        kind,
        mods: 0,
        pointer: 1,
        x: 0.0,
        y: 0.0,
        box_w: size.0,
        box_h: size.1,
        value: value.to_owned(),
        under: vec![],
    }
}

fn created(patches: &[Patch], tag: &str) -> Vec<u32> {
    patches
        .iter()
        .filter_map(|p| match p {
            Patch::Create { id, tag: t, .. } | Patch::CreateBefore { id, tag: t, .. } if t == tag => Some(*id),
            _ => None,
        })
        .collect()
}

fn sliders(patches: &[Patch]) -> Vec<u32> {
    patches
        .iter()
        .filter_map(|p| match p {
            Patch::Listen { id, event: e } if *e == event::INPUT => Some(*id),
            _ => None,
        })
        .collect()
}

#[test]
fn a_slider_dragged_does_not_snap_back_in_the_next_frame() {
    let mut live = open();
    let shown = live.show(0);
    let slider = sliders(&shown);
    let reply = live.event(&ev(slider[0], event::INPUT, "5.5", (0.0, 0.0)));
    let mut patches = reply.patches;
    patches.extend(live.tick().patches);
    for p in &patches {
        if let Patch::Prop { id, name, value } = p
            && name == "value"
            && *id == slider[0]
        {
            assert_eq!(value, "5.5", "the thumb the person holds is set back: {patches:?}");
        }
    }
}

#[test]
fn a_released_slider_leaves_the_last_draw_with_the_released_value() {
    let mut live = open();
    let shown = live.show(0);
    let id = created(&shown, "canvas")[0];
    let slider = sliders(&shown);
    live.event(&ev(id, event::RESIZE, "", (400.0, 300.0)));
    let mut asked = live.take_gpu();
    for v in ["1.5", "3.5", "5.5"] {
        live.event(&ev(slider[0], event::INPUT, v, (0.0, 0.0)));
        live.tick();
        asked.extend(live.take_gpu());
    }
    live.event(&ev(slider[0], event::CHANGE_VALUE, "5.5", (0.0, 0.0)));
    live.tick();
    asked.extend(live.take_gpu());
    live.tick();
    asked.extend(live.take_gpu());
    let programs = asked.iter().filter(|r| matches!(r, Request::GpuProgram { .. })).count();
    assert_eq!(programs, 1, "no recompile on a slider's move or release: {asked:?}");
    let last = asked
        .iter()
        .rev()
        .find_map(|r| match r {
            Request::GpuDraw { words, .. } => Some(f32::from_bits(words[0])),
            _ => None,
        })
        .expect("a draw");
    assert_eq!(last, 5.5);
}

#[test]
#[ignore = "prerelease"]
fn red_probe_a_surface_the_gpu_refuses_says_so_in_the_page() {
    // the shader holds an `f64`, which the GPU refuses (R001); the file checks, since the gpu-slot check is `wb check`'s
    let bad = FIELDS.replace(
        "  var d = uv * 150.0 - c\n",
        "  var d = uv * 150.0 - c\n  let wide: f64 = 1.5\n  if wide > 1.0 { d = d * 1.0 }\n",
    );
    assert_ne!(bad, FIELDS);
    let mut live = Live::open("fields.bench", &bad).expect("opens").expect("has views");
    let shown = live.show(0);
    let id = created(&shown, "canvas")[0];
    let mut all = live.event(&ev(id, event::RESIZE, "", (400.0, 300.0))).patches;
    all.extend(shown);
    assert!(live.take_gpu().is_empty(), "nothing is drawn");
    let said = format!("{all:?} {:?}", live.findings());
    assert!(
        said.contains("R001"),
        "the refusal is not shown anywhere (findings: {:?})",
        live.findings()
    );
}

#[test]
fn a_drag_step_on_the_fields_file_is_cheap() {
    // a preview rewrites a param's literal (`Live::in_force` changes); `Surfaces::on_build` sees that the build differs in
    // param values only and keeps its lowering and programs (once, it lowered the file again for each step).
    let mut live = open();
    let shown = live.show(0);
    let id = created(&shown, "canvas")[0];
    let slider = sliders(&shown);
    live.event(&ev(id, event::RESIZE, "", (400.0, 300.0)));
    live.take_gpu();
    let time = |live: &mut Live, v: &str| {
        let t = std::time::Instant::now();
        live.event(&ev(slider[0], event::INPUT, v, (0.0, 0.0)));
        live.tick();
        t.elapsed()
    };
    let mut steps = Vec::new();
    for i in 0..20 {
        steps.push(time(&mut live, &format!("{}.5", i)));
    }
    steps.sort();
    let median = steps[10];
    eprintln!("drag step median {median:?}");
    assert!(
        median < std::time::Duration::from_millis(16),
        "a drag step takes {median:?}"
    );
}

#[test]
fn a_slider_step_that_changes_a_literals_length_sends_no_new_program() {
    let mut live = open();
    let shown = live.show(0);
    let id = created(&shown, "canvas")[0];
    let slider = sliders(&shown);
    live.event(&ev(id, event::RESIZE, "", (400.0, 300.0)));
    let first = live.take_gpu();
    assert_eq!(
        first.iter().filter(|r| matches!(r, Request::GpuProgram { .. })).count(),
        1
    );
    for v in ["-7.25", "5.5", "-3.125", "6.0"] {
        live.event(&ev(slider[0], event::INPUT, v, (0.0, 0.0)));
        live.tick();
        let out = live.take_gpu();
        assert!(
            !out.iter().any(|r| matches!(r, Request::GpuProgram { .. })),
            "{v}: {out:?}"
        );
        assert!(out.iter().any(|r| matches!(r, Request::GpuDraw { .. })), "{v}: drawn");
    }
}
