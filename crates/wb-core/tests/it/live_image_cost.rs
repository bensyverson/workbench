//! What a 256 by 256 image costs a live frame when every pixel changes (`[image.node]`, leaf `PicRC4` criterion 1): the run's
//! step, the view drawn again, the diff, and the frame encoded with the pixels in its blob. The page's own share, one
//! `putImageData` of 256 KiB, is not here. The budget is a display frame at 60 Hz, 16.7 ms, and the dev machine is an
//! M5 Pro, so the bound is half of it (the budget has to hold on an M1 Air).
//!
//! `cargo test --release -p wb-core --test it timed_a_256_by_256 -- --nocapture` prints the figures; the gate runs it in the
//! test profile (the page's wasm is optimized, this is not, so the figure there is the worse one).

use std::time::{Duration, Instant};
use wb_abi::{Frame, Patch};
use wb_core::live::Live;

const SIDE: usize = 256;

/// A heat map: `step` rewrites every pixel (`how`), the view draws the state's bytes.
fn program(how: &str) -> String {
    format!(
        "bench 1
use view {{ Node, View, el, image }}

pub builder Heat {{ rate: int in 1...255 = 3 }}
record State {{ px: Bytes = Bytes([]), t: int = 0 }}

pub language Heat {{
  fn clock(p: Heat) -> Clock {{ return .frame }}
  fn init(p: Heat) -> State {{ return State(px: Bytes(count: {SIDE} * {SIDE} * 4)) }}
  fn step(st: inout State, p: Heat) {{
    st.t = (st.t + p.rate) % 251
{how}
  }}
}}

pub ui Heat {{
  /// The map
  fn map(st: State, p: Heat, v: View) -> Node {{
    return image({SIDE}, {SIDE}, st.px)
  }}
}}

pub let heat = Heat()
"
    )
}

/// Every byte set to a value that moves each frame: the kit's share of a frame, the program's own work being a call.
const FILL: &str = "    st.px.fill(u8(st.t))";

/// The same frame with the program computing each pixel itself in the interpreter (`setU32le` 65,536 times).
const PER_PIXEL: &str = "    for i in 0 ..< 65536 {
      st.px.setU32le(i * 4, u32(st.t * 16777216 + i))
    }";

struct Cost {
    median: Duration,
    worst: Duration,
    pixel_patches: usize,
    frame_bytes: usize,
}

fn measure(how: &str, frames: usize) -> Cost {
    let mut live = Live::open("heat.bench", &program(how))
        .expect("opens")
        .expect("has views");
    live.show(0);
    let mut times = Vec::new();
    let (mut pixel_patches, mut frame_bytes) = (0, 0);
    let mut out = Vec::new();
    for _ in 0..frames {
        let t = Instant::now();
        let reply = live.frame(1.0 / 60.0);
        let frame = Frame {
            patches: reply.patches.clone(),
            ..Frame::default()
        };
        frame.encode(&mut out);
        times.push(t.elapsed());
        let n = reply
            .patches
            .iter()
            .filter(|p| matches!(p, Patch::Pixels { .. }))
            .count();
        pixel_patches += n;
        frame_bytes = out.len();
    }
    times.sort();
    Cost {
        median: times[times.len() / 2],
        worst: *times.last().unwrap(),
        pixel_patches,
        frame_bytes,
    }
}

#[test]
fn timed_a_256_by_256_image_changing_every_frame_takes_under_half_a_frame() {
    let frames = 60;
    let c = measure(FILL, frames);
    let budget = Duration::from_secs_f64(1.0 / 60.0);
    eprintln!(
        "256x256 image, every pixel new each frame: median {:?}, worst {:?} of {frames} frames ({:.1}% of a 16.7 ms frame); {} pixel patches, {} byte frames",
        c.median,
        c.worst,
        c.median.as_secs_f64() / budget.as_secs_f64() * 100.0,
        c.pixel_patches,
        c.frame_bytes
    );
    assert_eq!(
        c.pixel_patches, frames,
        "one patch for each frame: the pixels moved each time"
    );
    assert!(
        c.frame_bytes > SIDE * SIDE * 4 && c.frame_bytes < SIDE * SIDE * 4 + 4096,
        "the pixels are in the blob once"
    );
    assert!(
        c.median < budget / 2,
        "a frame takes {:?} of a {:?} budget",
        c.median,
        budget
    );
}

#[test]
#[ignore = "prerelease"]
fn a_program_that_computes_every_pixel_itself_is_the_interpreters_cost_not_the_kits() {
    // a measurement, not a check: what the same frame costs when the Program writes the 65,536 pixels itself
    let c = measure(PER_PIXEL, 10);
    eprintln!("per-pixel program: median {:?}, worst {:?}", c.median, c.worst);
}
