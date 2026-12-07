//! Review probes (rev64b-wb) for `[control.to]`: kinds the checker accepts must play at run time.

use wb_abi::schema::event;
use wb_abi::{Event, Patch};
use wb_core::live::Live;

const SOURCE: &str = r#"bench 1
use "view" { Node, View, el, text }

record State { n: int }
enum Shape { disc, ring }
pub builder Dev { n: f64 in 0...4 = 1.0, shape: Shape = .disc, title: String = "a", on: bool = false }
pub language Dev {
  fn clock(p: Dev) -> Clock { return .demand }
  fn init(p: Dev) -> State { return State(n: 0) }
  fn step(st: inout State, p: Dev) {}
}
pub let dev = Dev().n(1.0).shape(.disc).title("a").on(false)

pub ui Dev {
  /// Shape
  control shapec = .choice(to: (p) => p.shape)
  /// Title
  control titlec = .text(to: (p) => p.title)
  /// On
  control onc = .toggle(to: (p) => p.on)
  /// Readout
  /// The Program's gain.
  fn readout(st: State, p: Dev, v: View) -> Node { return el(.div, .(), [text("gain {p.n:.2}")]) }
}
"#;

fn ev(node: u32, kind: u32, value: &str) -> Event {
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
        value: value.to_owned(),
        under: vec![],
    }
}

/// A choice, text or toggle Control with `to:` passes the checker; its change must write the literal or say why not.
#[test]
#[ignore = "red probe for non-number to: targets write nothing"]
fn red_probe_non_number_to_targets_play() {
    let mut live = Live::open("dev.bench", SOURCE).expect("opens").expect("has views");
    let at = live
        .views()
        .iter()
        .position(|v| v.name == "controls")
        .expect("controls");
    let shown = live.show(at);
    let listens: Vec<(u32, u32)> = shown
        .iter()
        .filter_map(|p| match p {
            Patch::Listen { id, event } => Some((*id, *event)),
            _ => None,
        })
        .collect();
    let mut wrote = 0;
    for (id, kind) in listens {
        if kind == event::CHANGE_VALUE || kind == event::INPUT {
            let r = live.event(&ev(id, event::CHANGE_VALUE, "ring"));
            if r.commit.is_some() {
                wrote += 1;
            }
        }
    }
    assert!(wrote > 0, "a choice/text/toggle Control with to: wrote nothing");
}
