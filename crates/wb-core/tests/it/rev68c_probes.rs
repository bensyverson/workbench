//! Review probes for the redraw key (rev68c): a view that reads a list the step changes in place, at the same length,
//! must still be drawn when it moves.

use wb_abi::Patch;
use wb_core::live::Live;

const SOURCE: &str = r#"bench 1
use "view" { Node, View, el, text }

record State { trail: [f64], n: int }
pub builder Synth { gain: f64 in 0...1 = 0.5 }
pub language Synth {
  fn clock(p: Synth) -> Clock { return .audio(rate: 48000, block: 256) }
  fn init(p: Synth) -> State { return State(trail: [0.0, 0.0], n: 0) }
  fn step(st: inout State, p: Synth, audio: inout Stereo) {
    st.n += 1
    st.trail[0] = f64(st.n)
    for i in 0 ..< audio.left.count {
      audio.left[i] = f32(0.0)
      audio.right[i] = f32(0.0)
    }
  }
}
pub let synth = Synth()

pub ui Synth {
  fn head(st: State, p: Synth, v: View) -> Node { return el(.div, .(), [text("head {st.trail[0]}")]) }
}
"#;

fn texts(patches: &[Patch]) -> Vec<String> {
    patches
        .iter()
        .filter_map(|p| match p {
            Patch::Text { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn a_list_changed_in_place_at_the_same_length_redraws_its_view() {
    let mut live = Live::open("a.bench", SOURCE).expect("opens").expect("has views");
    live.show(0);
    let mut seen = Vec::new();
    for _ in 0..3 {
        live.pull_audio(2);
        seen.extend(texts(&live.frame(1.0 / 60.0).patches));
    }
    assert!(
        seen.len() >= 2 && seen.windows(2).all(|w| w[0] != w[1]),
        "each frame after a step shows the new head: {seen:?}"
    );
    assert_eq!(
        live.draws()[0],
        4,
        "shown once, then drawn at each of three moving frames"
    );
}
