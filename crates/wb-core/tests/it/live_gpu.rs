//! The fields example's view in the live page: its surface is a canvas the page sizes, drawn by the GPU requests, and
//! a slider moves the picture's uniforms without making a new program (leaf mgp1Vd).

use wb_abi::schema::event;
use wb_abi::{Event, GpuTable, Patch, Request};
use wb_core::live::Live;

const FIELDS: &str = include_str!("../../../../examples/fields-live/fields.bench");

fn open() -> Live {
    Live::open("fields.bench", FIELDS).expect("opens").expect("has views")
}

fn event_of(node: u32, kind: u32, value: &str, size: (f32, f32)) -> Event {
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

fn canvas(patches: &[Patch]) -> u32 {
    patches
        .iter()
        .find_map(|p| match p {
            Patch::Create { id, tag, .. } | Patch::CreateBefore { id, tag, .. } if tag == "canvas" => Some(*id),
            _ => None,
        })
        .expect("a canvas")
}

/// The range inputs of the view, in the order the view makes them: the nodes that listen to `INPUT`.
fn sliders(patches: &[Patch]) -> Vec<u32> {
    patches
        .iter()
        .filter_map(|p| match p {
            Patch::Listen { id, event: e } if *e == event::INPUT => Some(*id),
            _ => None,
        })
        .collect()
}

fn programs(rs: &[Request]) -> usize {
    rs.iter().filter(|r| matches!(r, Request::GpuProgram { .. })).count()
}

fn draw(rs: &[Request]) -> (u32, u32, u32, Vec<f32>) {
    let mut found = rs.iter().filter_map(|r| match r {
        Request::GpuDraw {
            node,
            width,
            height,
            words,
            ..
        } => Some((
            *node,
            *width,
            *height,
            words.iter().map(|w| f32::from_bits(*w)).collect(),
        )),
        _ => None,
    });
    let d = found.next().expect("a draw");
    assert!(found.next().is_none(), "one draw: {rs:?}");
    d
}

#[test]
fn the_view_makes_a_canvas_and_draws_once_the_page_has_sized_it() {
    let mut live = open();
    let shown = live.show(0);
    let id = canvas(&shown);
    assert!(
        shown.contains(&Patch::MarkBox { id }),
        "the page reports the canvas's size"
    );
    assert!(
        live.take_gpu().is_empty(),
        "nothing is drawn before the canvas has a size"
    );

    let reply = live.event(&event_of(id, event::RESIZE, "", (400.0, 300.0)));
    assert!(reply.patches.is_empty(), "{:?}", reply.patches);
    let asked = live.take_gpu();
    assert_eq!(programs(&asked), 1, "{asked:?}");
    let table = asked
        .iter()
        .find_map(|r| match r {
            Request::GpuProgram { table, .. } => Some(GpuTable::decode(table).expect("a table")),
            _ => None,
        })
        .expect("a program");
    let names: Vec<&str> = table.uniforms.iter().map(|u| u.name.as_str()).collect();
    assert_eq!(names, ["u_a", "u_c", "wb_resolution", "wb_frame"]);
    let (node, w, h, words) = draw(&asked);
    assert_eq!((node, w, h), (id, 400, 300));
    // the angle and the center are the file's params, as the Program holds them
    assert_eq!(words[..3], [2.4, 75.0, 75.0]);
    // the frame is the unit square in a y-up view: it starts at the origin and steps by one
    assert_eq!(words[5..], [0.0, 0.0, 1.0, 1.0]);
    assert_eq!(words[3..5], [400.0, 300.0]);
    assert!(live.take_gpu().is_empty(), "the requests are given once");
}

#[test]
fn each_slider_shows_the_value_its_param_holds() {
    let mut live = open();
    let shown = live.show(0);
    let values: Vec<&str> = shown
        .iter()
        .filter_map(|p| match p {
            Patch::Prop { name, value, .. } if name == "value" => Some(value.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(values, ["2.4", "75", "75"]);
}

#[test]
fn a_slider_moves_the_uniforms_and_makes_no_new_program() {
    let mut live = open();
    let shown = live.show(0);
    let id = canvas(&shown);
    let slider = sliders(&shown);
    assert_eq!(slider.len(), 3, "the three params are sliders");
    live.event(&event_of(id, event::RESIZE, "", (400.0, 300.0)));
    assert_eq!(programs(&live.take_gpu()), 1);

    // the angle is dragged: a preview now, applied by the next frame
    live.event(&event_of(slider[0], event::INPUT, "5.5", (0.0, 0.0)));
    live.tick();
    let moved = live.take_gpu();
    assert_eq!(programs(&moved), 0, "the same shader: {moved:?}");
    let (node, w, h, words) = draw(&moved);
    assert_eq!((node, w, h), (id, 400, 300));
    assert_eq!(words[..3], [5.5, 75.0, 75.0]);

    // the center's x: another uniform, still the same program
    live.event(&event_of(slider[1], event::INPUT, "20", (0.0, 0.0)));
    live.tick();
    let moved = live.take_gpu();
    assert_eq!(programs(&moved), 0, "{moved:?}");
    assert_eq!(draw(&moved).3[..3], [5.5, 20.0, 75.0]);

    // the release writes the literal into the text
    let reply = live.event(&event_of(slider[1], event::CHANGE_VALUE, "20", (0.0, 0.0)));
    assert!(reply.commit.is_some(), "one edit of the text");
    assert!(live.in_force().contains("cx(param(20"), "{}", live.in_force());
    assert_eq!(programs(&live.take_gpu()), 0);
}

#[test]
fn a_new_size_draws_again_with_the_same_program() {
    let mut live = open();
    let id = canvas(&live.show(0));
    live.event(&event_of(id, event::RESIZE, "", (400.0, 300.0)));
    assert_eq!(programs(&live.take_gpu()), 1);
    live.event(&event_of(id, event::RESIZE, "", (800.0, 600.0)));
    let again = live.take_gpu();
    assert_eq!(programs(&again), 0);
    let (_, w, h, _) = draw(&again);
    assert_eq!((w, h), (800, 600));
}
