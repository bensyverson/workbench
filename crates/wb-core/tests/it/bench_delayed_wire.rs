//! A delayed wire's record crosses a millisecond after the instant that sent it ([wb.self-loop]: the consumer reads
//! the previous instant's value), and the page runs that crossing itself. A workbench of demand parts that plays no
//! sound takes no display frames, so a crossing left pending would wait for the next input — while `wb play` runs
//! every instant that is due (its README: records left waiting never wait for "an input that may never come"). The
//! fixture is the loop shape the workbench-page camera and Lens Bench use: two demand parts, the scene's request
//! going back to the lens delayed.

use wb_core::headless::{Page, batch_text};
use wb_core::texts::{Doc, Open, PackageDoc};

const SENDER: &str = r#"bench 1
use view { Node, View, Extent, el, send }

export record Ping { n: int = 0 }
export record Pong { n: int = 0 }

export builder Sender {}

record State { count: int = 0 }

pub language Sender {
  fn clock(p: Sender) -> Clock { return .demand }
  fn init(p: Sender) -> State { return State(count: 0) }
  fn step(st: inout State, p: Sender, ping: [Ping last 1], pong: inout [Pong max 4]) {
    for x in ping {
      st.count = x.n
      pong.push(Pong(n: x.n))
    }
  }
  fn text(st: State, p: Sender) -> String { return "sender count {st.count}" }
}

frame Plot: 2

pub ui Sender {
  control ping = .record
  frame Plot(st: State, p: Sender) -> Extent {
    return Extent(min: vec2(0.0, 0.0), max: vec2(10.0, 10.0))
  }
  /// Plot
  fn plot(st: State, p: Sender, w: View) -> Node @ Plot {
    return el(.svg, .(), [
      el(.rect, .(x: 0.0, y: 0.0, width: 10.0, height: 10.0, on: send(ping, Ping(n: 1))), []),
    ])
  }
}
"#;

const RECEIVER: &str = r#"bench 1
use sender { Pong }

export builder Receiver {}

record State { heard: int = 0 }

pub language Receiver {
  fn clock(p: Receiver) -> Clock { return .demand }
  fn init(p: Receiver) -> State { return State(heard: 0) }
  fn step(st: inout State, p: Receiver, pong: [Pong last 1]) {
    for x in pong { st.heard = x.n }
  }
  fn text(st: State, p: Receiver) -> String { return "receiver heard {st.heard}" }
}
"#;

fn workbench(clock: &str) -> String {
    format!(
        "bench 1
use workbench {{ Workbench }}
use sender {{ Sender }}
use receiver {{ Receiver }}

let sender = Sender()
let receiver = Receiver()

pub let w = Workbench()
  .part(sender)
  .part(receiver)
  .wire(from: sender.out.pong, to: receiver.in.pong, delay: true)
  .show(sender.view.plot)
{clock}"
    )
}

fn page(text: &str) -> Page {
    let pkg = |label: &str, name: &str, bytes: &str| PackageDoc {
        label: label.into(),
        files: vec![Doc {
            path: name.into(),
            bytes: bytes.into(),
        }],
    };
    Page::open(Open {
        book: Vec::new(),
        program: Some(("main.bench".into(), text.into())),
        packages: vec![
            pkg("sender", "sender.bench", SENDER),
            pkg("receiver", "receiver.bench", RECEIVER),
        ],
    })
}

fn run(page: &mut Page, script: &str) -> String {
    let b = page.run_script(script);
    batch_text(&b)
}

/// The press plays a `Ping` into the sender, which steps and sends a `Pong` on the delayed wire. The crossing is a
/// millisecond later, and the page runs it: the receiver holds the record after the press alone, with no second
/// input to carry it.
#[test]
fn a_delayed_wire_s_record_reaches_its_consumer_without_another_input() {
    let mut page = page(&workbench(""));
    let text = run(&mut page, "press view=sender.plot at=1,1\n");
    assert!(!text.contains("error"), "the press played: {text}");
    let text = run(&mut page, "expect state=sender.count value=1\n");
    assert!(!text.contains("error"), "the sender stepped on the input: {text}");
    let text = run(&mut page, "expect state=receiver.heard value=1\n");
    assert!(
        !text.contains("error"),
        "the delayed wire's record crossed and the receiver took it, without a second input: {text}"
    );
}

/// The same under `.clock(.none)`, the workbench-page camera's shape: `.none` steps the run only when an input
/// arrives ([wb.clock]), and the crossing is the input's own, not a clock's.
#[test]
fn the_crossing_runs_under_clock_none_too() {
    let mut page = page(&workbench("  .clock(.none)\n"));
    let text = run(&mut page, "press view=sender.plot at=1,1\n");
    assert!(!text.contains("error"), "the press played: {text}");
    let text = run(&mut page, "expect state=receiver.heard value=1\n");
    assert!(
        !text.contains("error"),
        "the crossing ran under `.clock(.none)` too: {text}"
    );
}
