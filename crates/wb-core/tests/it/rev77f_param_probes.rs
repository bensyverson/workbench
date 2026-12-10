//! Probes of a played param's reach into the Program's views (review of 8428ab5e, rev77f).

use wb_abi::schema::event;
use wb_abi::{Event, Patch};
use wb_core::live::Live;

const SOURCE: &str = r#"bench 1
use view { Node, View, el, text }

record State { v: f64 }
pub builder Dev { n: f64 in 0...4 = 1.0 }
pub language Dev {
  fn clock(p: Dev) -> Clock { return .tick(seconds: 0.1) }
  fn init(p: Dev) -> State { return State(v: 0.0) }
  fn step(st: inout State, p: Dev) { st.v = gain.value
  }
}

let gain = param(0.25 + 0.25, in: 0.0...2.0)
let count = param(1 + 2, in: 1...9)
pub let dev = Dev().n(1.0)

pub ui Dev {
  fn readout(st: State, p: Dev, v: View) -> Node { return el(.div, .(), [text("st {st.v:.2} view {gain.value:.2} {count.value}")]) }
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

fn open(text: &str) -> Live {
    Live::open("dev.bench", text).expect("opens").expect("has views")
}

fn index_of(live: &Live, name: &str) -> usize {
    live.views().iter().position(|v| v.name == name).expect(name)
}

fn slider(patches: &[Patch], name: &str) -> u32 {
    patches
        .iter()
        .find_map(|p| match p {
            Patch::Attr { id, name: n, value } if n == "data-slider" && value == name => Some(*id),
            _ => None,
        })
        .expect("slider")
}

fn last(patches: &[Patch]) -> Option<String> {
    patches.iter().rev().find_map(|p| match p {
        Patch::Text { text, .. } | Patch::TextNode { text, .. } if text.contains("view") => Some(text.clone()),
        _ => None,
    })
}

fn readout(live: &mut Live) -> String {
    let i = index_of(live, "readout");
    last(&live.show(i)).expect("readout")
}

#[test]
fn a_seek_shows_the_params_the_run_had_then() {
    let mut live = open(SOURCE);
    let params = live.show(index_of(&live, "params"));
    let gain = slider(&params, "gain");
    live.frame(0.25);
    live.event(&ev(gain, event::INPUT, "1.5"));
    live.frame(0.25);
    assert!(readout(&mut live).ends_with("view 1.50 3"));
    live.seek(wb_run::Seconds::ZERO);
    live.frame(0.0);
    assert!(readout(&mut live).ends_with("view 0.50 3"), "a seek before the play");
    live.seek(wb_run::Seconds::from_f64(0.45).unwrap());
    assert!(readout(&mut live).ends_with("view 1.50 3"), "a seek past it");
}

#[test]
fn an_int_param_and_a_retext_show_what_the_run_reads() {
    let mut live = open(SOURCE);
    let params = live.show(index_of(&live, "params"));
    let count = slider(&params, "count");
    live.event(&ev(count, event::INPUT, "7"));
    live.frame(0.25);
    assert!(readout(&mut live).ends_with("view 0.50 7"));
    let r = live.retext(&SOURCE.replace("0.25 + 0.25", "0.25 + 0.5"));
    assert!(r.is_ok());
    live.frame(0.25);
    assert!(readout(&mut live).ends_with("st 0.75 view 0.75 7"));
    let r = live.retext(&SOURCE.replace("in: 1...9", "in: 1...5").replace("1 + 2", "1 + 1"));
    assert!(r.is_ok());
    live.frame(0.25);
    assert!(
        readout(&mut live).ends_with("st 0.50 view 0.50 2"),
        "a set the new range refuses is dropped, in the views too"
    );
}

mod composed {
    use super::*;
    use wb_abi::RunFile;
    use wb_core::live_bench::LiveBench;

    const DIAL: &str = r#"bench 1
use view { Node, View, el, text }

export builder Dial {
  amount: Param<f64>,
}

record State {
  out reading: f64,
}

pub language Dial {
  fn clock(p: Dial) -> Clock { return .tick(seconds: 0.1) }
  fn init(p: Dial) -> State { return State(reading: p.amount.value) }
  fn step(st: inout State, p: Dial) {
    st.reading = p.amount.value
  }
}

pub ui Dial {
  fn face(st: State, p: Dial, v: View) -> Node { return el(.div, .(), [text("gain {p.amount.value:.2} st {st.reading:.2}")]) }
}
"#;

    const PAGE: &str = r#"bench 1
use workbench { Workbench }
use dial { Dial }

let slider = param(0.25 + 0.25, in: 0.0...10.0)
let a = Dial().amount(slider)
let b = Dial().amount(slider)
pub let w = Workbench()
  .part(a)
  .part(b)
  .show(.row(items: [(1, a.view.face), (1, b.view.face), (1, .params)]))
"#;

    #[test]
    fn a_played_slider_reaches_both_parts_views() {
        let files = vec![RunFile {
            pkg: 0,
            path: "dial/dial.bench".into(),
            bytes: DIAL.into(),
        }];
        let mut lb = LiveBench::open("p.bench", PAGE, &files).unwrap().unwrap();
        let shown = lb.show();
        let node = slider(&shown, "slider");
        let mut all = Vec::new();
        let mut seen = 0;
        for v in ["3.5", "3.5", "6.0"] {
            all.extend(lb.event(&ev(node, event::INPUT, v)));
            for _ in 0..3 {
                all.extend(lb.frame(0.2));
            }
            let ts: Vec<String> = all
                .iter()
                .filter_map(|p| match p {
                    Patch::Text { text, .. } | Patch::TextNode { text, .. } if text.contains("gain") => {
                        Some(text.clone())
                    }
                    _ => None,
                })
                .collect();
            let want = format!(
                "gain {:.2} st {:.2}",
                v.parse::<f64>().unwrap(),
                v.parse::<f64>().unwrap()
            );
            assert!(ts.is_empty() || ts.iter().all(|t| *t == want), "{v}: {ts:?}");
            seen += ts.len();
            all.clear();
        }
        assert!(seen >= 4, "both parts drew the played values");
    }
}

mod fit_agree {
    use wb_core::live_bench::{layer_box, layer_px};
    use wb_ui::node::{Extent, Fit};

    /// The page's fit (`fitRect`) of the fractions `layer_box` gives equals `layer_px`, for both y directions, several
    /// pane shapes, a negative-scale place and an offset.
    #[test]
    fn layer_px_is_the_page_s_fit_of_layer_box() {
        for y_up in [false, true] {
            for pane in [[600.0_f64, 300.0], [300.0, 600.0], [400.0, 400.0], [713.0, 97.0]] {
                for place in [
                    (vec![4.0], vec![-20.0, -20.0]),
                    (vec![0.5, 2.0], vec![3.0, 1.0]),
                    (vec![-1.0, 1.0], vec![10.0, 0.0]),
                ] {
                    let bottom = Extent {
                        min: [0.0, 0.0],
                        max: [30.0, 20.0],
                        y_up,
                        fit: Fit::Uniform,
                    };
                    let mine = Extent {
                        min: [0.0, 0.0],
                        max: [10.0, 8.0],
                        y_up: !y_up,
                        fit: Fit::Uniform,
                    };
                    let f = layer_box(&place, &mine, &bottom).unwrap();
                    let aspect = 30.0 / 20.0;
                    let fw = pane[0].min(pane[1] * aspect);
                    let fh = fw / aspect;
                    let (ox, oy) = ((pane[0] - fw) / 2.0, (pane[1] - fh) / 2.0);
                    let want = [ox + f[0] * fw, oy + f[1] * fh, f[2] * fw, f[3] * fh];
                    let got = layer_px(&place, &mine, &bottom, pane).unwrap();
                    for i in 0..4 {
                        assert!(
                            (want[i] - got[i]).abs() < 1e-6,
                            "y_up {y_up} {pane:?} {place:?}: {want:?} vs {got:?}"
                        );
                    }
                    // a stretched bottom: the whole pane
                    let st = Extent {
                        fit: Fit::Stretch,
                        ..bottom
                    };
                    let f = layer_box(&place, &mine, &st).unwrap();
                    let got = layer_px(&place, &mine, &st, pane).unwrap();
                    let want = [f[0] * pane[0], f[1] * pane[1], f[2] * pane[0], f[3] * pane[1]];
                    for i in 0..4 {
                        assert!(
                            (want[i] - got[i]).abs() < 1e-6,
                            "stretch y_up {y_up} {pane:?}: {want:?} vs {got:?}"
                        );
                    }
                }
            }
        }
    }
}
