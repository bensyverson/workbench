//! A native input bound to a target (`on: bind(<target>)`, VIEWS.md `[gesture.bind]`) shows the target's value now,
//! whether or not the target's type has a range: a number target with no range takes its `min` and `max` from the
//! element (`[gesture.range]`), and its value is still the literal the text holds (leaf dzJcwU, Lens Bench's
//! thickness column, which showed empty).

use wb_abi::Patch;
use wb_core::live::Live;

const SOURCE: &str = r#"bench 1
use "view" { Node, View, el, text, bind }

record State { n: int }
pub builder Dev { ranged: f64 in 0...10 = 1.0, open: f64 = 1.0 }
pub language Dev {
  fn clock(p: Dev) -> Clock { return .demand }
  fn init(p: Dev) -> State { return State(n: 0) }
  fn step(st: inout State, p: Dev) {}
}
pub let dev = Dev().ranged(2.5).open(7.25)

pub ui Dev {
  /// Fields
  /// Two number inputs.
  fn fields(st: State, p: Dev, v: View) -> Node {
    return el(.div, .(), [
      el(.input, .(kind: .number, min: 0.0, max: 10.0, on: bind(p.ranged)), []),
      el(.input, .(kind: .number, min: 0.0, max: 10.0, on: bind(p.open)), []),
    ])
  }
}
"#;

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
fn a_number_input_bound_to_a_target_with_no_range_shows_the_literal_too() {
    let mut live = Live::open("dev.bench", SOURCE).expect("opens").expect("has views");
    let at = live.views().iter().position(|v| v.name == "fields").expect("the view");
    let shown = live.show(at);
    let vals = values(&shown);
    assert!(
        vals.contains(&"2.5".to_owned()),
        "the ranged target's literal: {vals:?}"
    );
    assert!(
        vals.contains(&"7.25".to_owned()),
        "the unranged target's literal: {vals:?}"
    );
}
