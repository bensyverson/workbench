//! qwen-wire's review probes of 1a402e14 (a delayed wire's crossing runs after each input): the page's own
//! record must replay to the state the page stands in; wb play's algorithm (feed the whole log, then step while
//! instants are due) run on the page's log must reach the page's instants; a feedback loop through a delayed
//! wire must stay bounded and say when it does not settle; a record crosses once per input, neither twice nor
//! never. The plain fixtures are the commit's own (bench_delayed_wire.rs); the loop adds a receiver that
//! answers and a second sender input the answer loops into, closing sender -> receiver -> sender.

use bench_check::{MemorySources, check};
use bench_eval::{Budget, Program};
use wb_core::headless::{Page, Row, batch_text};
use wb_core::texts::{Doc, Open, PackageDoc};
use wb_run::{RunOptions, WorkbenchRun, replay_workbench};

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

/// The sender that also takes the loop's answer: `again` is a wire input, never the control's, so the
/// control's play and the feedback wire never meet on one port.
const SENDER_LOOP: &str = r#"bench 1
use view { Node, View, Extent, el, send }

export record Ping { n: int = 0 }
export record Pong { n: int = 0 }

export builder Sender {}

record State { count: int = 0 }

pub language Sender {
  fn clock(p: Sender) -> Clock { return .demand }
  fn init(p: Sender) -> State { return State(count: 0) }
  fn step(st: inout State, p: Sender, ping: [Ping last 1], again: [Ping last 1], pong: inout [Pong max 4]) {
    for x in ping {
      st.count = x.n
      pong.push(Pong(n: x.n))
    }
    for x in again {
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

/// The receiver that answers: every `Pong` it reads goes back as a `Ping`, closing the loop.
const RECEIVER_LOOP: &str = r#"bench 1
use sender { Pong, Ping }

export builder Receiver {}

record State { heard: int = 0 }

pub language Receiver {
  fn clock(p: Receiver) -> Clock { return .demand }
  fn init(p: Receiver) -> State { return State(heard: 0) }
  fn step(st: inout State, p: Receiver, pong: [Pong last 1], back: inout [Ping max 4]) {
    for x in pong {
      st.heard = x.n
      back.push(Ping(n: x.n))
    }
  }
  fn text(st: State, p: Receiver) -> String { return "receiver heard {st.heard}" }
}
"#;

fn workbench(wires: &str) -> String {
    format!(
        "bench 1
use workbench {{ Workbench }}
use sender {{ Sender }}
use receiver {{ Receiver }}

let sender = Sender()
let receiver = Receiver()

pub let w = Workbench()
  .part(sender)
  .part(receiver){wires}
  .show(sender.view.plot)"
    )
}

fn plain() -> String {
    workbench("\n  .wire(from: sender.out.pong, to: receiver.in.pong, delay: true)")
}

fn looped() -> String {
    workbench(
        "\n  .wire(from: sender.out.pong, to: receiver.in.pong, delay: true)\n  .wire(from: receiver.out.back, to: sender.in.again, delay: true)",
    )
}

/// A headless page of the fixture, whose `record file=` line's bytes the probes read back.
struct Captured {
    page: Page,
}

impl Captured {
    fn new(sender: &str, receiver: &str, text: &str) -> Captured {
        let pkg = |label: &str, name: &str, bytes: &str| PackageDoc {
            label: label.into(),
            files: vec![Doc {
                path: name.into(),
                bytes: bytes.into(),
            }],
        };
        let page = Page::open(Open {
            book: Vec::new(),
            program: Some(("main.bench".into(), text.into())),
            packages: vec![
                pkg("sender", "sender.bench", sender),
                pkg("receiver", "receiver.bench", receiver),
            ],
        });
        Captured { page }
    }

    fn run(&mut self, script: &str) -> String {
        let b = self.page.run_script(script);
        batch_text(&b)
    }

    /// Runs a script ending in `record file=`, and hands back the batch text and the record it wrote.
    fn run_for_record(&mut self, script: &str) -> (String, wb_run::WorkbenchRecord) {
        let b = self.page.run_script(script);
        let text = batch_text(&b);
        let mut bytes: Option<Vec<u8>> = None;
        for block in &b.blocks {
            for row in &block.rows {
                if let Row::File { bytes: bts, .. } = row {
                    bytes = Some(bts.clone());
                }
            }
        }
        let bytes = bytes.expect("the record verb wrote a file row");
        let json = String::from_utf8(bytes).expect("the record is text");
        let v = wb_base::parse(&json).expect("the record parses");
        let record = wb_run::WorkbenchRecord::from_json(&v).expect("the record is a workbench record");
        (text, record)
    }
}

/// The fixture checked and composed the way `Page::open` does, for the runs a probe drives itself.
fn fixture(sender: &str, receiver: &str, text: &str) -> (bench_check::Checked, wb_run::Composed) {
    let m: &'static MemorySources = Box::leak(Box::new(
        MemorySources::new()
            .with_package("sender", sender)
            .with_package("receiver", receiver),
    ));
    let ck = check("main.bench", text, m);
    assert!(
        ck.ok(),
        "the fixture does not check: {:?}",
        ck.diagnostics
            .iter()
            .map(|d| format!("{} {}", d.diagnostic.code, d.diagnostic.message))
            .collect::<Vec<_>>()
    );
    let mut built = Program::build(&ck, Budget::default()).expect("the fixture builds");
    let c = wb_workbench::compose(&ck, &mut built.program, "w");
    let composed = c.record.expect("the fixture composes");
    drop(built);
    (ck, composed)
}

/// (stamp, the parts that stepped) of every instant of a record.
fn instants_of(record: &wb_run::WorkbenchRecord) -> Vec<(String, Vec<String>)> {
    record
        .instants
        .iter()
        .map(|x| (x.t.text(), x.parts.iter().map(|(p, _)| p.clone()).collect()))
        .collect()
}

/// How many of a part's steps a record holds.
fn steps_of(record: &wb_run::WorkbenchRecord, part: &str) -> usize {
    record
        .instants
        .iter()
        .filter(|x| x.parts.iter().any(|(p, _)| p == part))
        .count()
}

/// The page's record replayed through wb-run's replay must reach the state the page stands in, every instant
/// alike (the first must-never: a run and its replay disagree).
#[test]
fn the_pages_record_replays_to_the_state_the_page_stands_in() {
    let text = plain();
    let mut cap = Captured::new(SENDER, RECEIVER, &text);
    let out = cap.run("press view=sender.plot at=1,1\n");
    assert!(!out.contains("error"), "the press played: {out}");
    let out = cap.run("press view=sender.plot at=2,2\n");
    assert!(!out.contains("error"), "the second press played: {out}");
    let (out, record) = cap.run_for_record("record file=rec.json\n");
    assert!(!out.contains("error"), "the record was written: {out}");
    let (ck, composed) = fixture(SENDER, RECEIVER, &text);
    let replay = replay_workbench(&ck, &composed, &record, RunOptions::default()).expect("the record replays");
    let mut bad: Vec<String> = Vec::new();
    if let Some(d) = &replay.diverged {
        bad.push(format!("the replay diverged: {} (at {:?})", d.message, d.t));
    }
    let live = instants_of(&record);
    let again = instants_of(&replay.run.record());
    if live.len() != again.len() {
        bad.push(format!(
            "the page logged {} instants, the replay logged {}",
            live.len(),
            again.len()
        ));
    }
    for (k, (a, b)) in live.iter().zip(again.iter()).enumerate() {
        if a != b {
            bad.push(format!("instant {k}: the page has {a:?}, the replay {b:?}"));
        }
    }
    let page_state = cap.page.run().bench().expect("the bench").part_state_json("receiver");
    let replay_state = replay.run.state_json("receiver");
    if page_state != replay_state {
        bad.push(format!(
            "the receiver's state differs: the page {:?}, the replay {:?}",
            page_state, replay_state
        ));
    }
    for b in &bad {
        println!("DISAGREEMENT: {b}");
    }
    assert!(
        bad.is_empty(),
        "{} disagreements between the page's run and its replay:\n{}",
        bad.len(),
        bad.join("\n")
    );
}

/// wb play feeds a whole log, then steps while instants are due; on the page's own log that algorithm must
/// reach the page's instants and state — the live session and the log player are the same run.
#[test]
fn wb_play_s_algorithm_on_the_pages_log_reaches_the_pages_instants() {
    let text = plain();
    let mut cap = Captured::new(SENDER, RECEIVER, &text);
    cap.run("press view=sender.plot at=1,1\n");
    cap.run("press view=sender.plot at=2,2\n");
    let (out, record) = cap.run_for_record("record file=rec.json\n");
    assert!(!out.contains("error"), "the record was written: {out}");
    let (ck, composed) = fixture(SENDER, RECEIVER, &text);
    let mut run = WorkbenchRun::start(
        &ck,
        &composed,
        RunOptions {
            hash_every: record.hash_every,
            ..RunOptions::default()
        },
    )
    .expect("the run starts");
    let mut bad: Vec<String> = Vec::new();
    for (n, i) in record.inputs.iter().enumerate() {
        if let Err(e) = run.input(i.clone()) {
            bad.push(format!("input {n} at {} was refused: {}", i.t.text(), e.message));
        }
    }
    let mut played: Vec<(String, Vec<String>)> = Vec::new();
    let mut capped = false;
    while let Some(_t) = run.next_instant() {
        if played.len() >= 100_000 {
            capped = true;
            break;
        }
        let before = run.hashes().len();
        run.step();
        if run.hashes().len() == before {
            continue;
        }
        let h = run.hashes().last().expect("a hash was pushed");
        played.push((h.t.text(), h.parts.iter().map(|(p, _)| p.clone()).collect()));
    }
    if capped {
        bad.push("the play's algorithm hit its 100_000-instant cap".to_string());
    }
    let live = instants_of(&record);
    if live.len() != played.len() {
        bad.push(format!(
            "the page logged {} instants, the play's algorithm ran {}",
            live.len(),
            played.len()
        ));
    }
    for (k, (a, b)) in live.iter().zip(played.iter()).enumerate() {
        if a != b {
            bad.push(format!("instant {k}: the page has {a:?}, the play ran {b:?}"));
        }
    }
    let page_state = cap.page.run().bench().expect("the bench").part_state_json("receiver");
    let play_state = run.state_json("receiver");
    if page_state != play_state {
        bad.push(format!(
            "the receiver's state differs: the page {:?}, the play {:?}",
            page_state, play_state
        ));
    }
    for b in &bad {
        println!("DISAGREEMENT: {b}");
    }
    assert!(
        bad.is_empty(),
        "{} disagreements between the page and wb play's algorithm on its log:\n{}",
        bad.len(),
        bad.join("\n")
    );
}

/// A feedback loop through delayed wires must stay bounded: one press runs the crossing budget and no more,
/// and a second press does not let the pending grow without bound (the third must-never: hangs or grows).
#[test]
fn a_feedback_loop_through_delayed_wires_stays_bounded() {
    let text = looped();
    let mut cap = Captured::new(SENDER_LOOP, RECEIVER_LOOP, &text);
    let (out, first) = cap.run_for_record("press view=sender.plot at=1,1\nrecord file=rec.json\n");
    assert!(!out.contains("error"), "the press played: {out}");
    let n1 = first.instants.len();
    println!("instants after one press into the loop: {n1}");
    assert!(
        n1 <= 1002,
        "one press ran {n1} instants; the crossing budget is 1000 per input"
    );
    let (out, second) = cap.run_for_record("press view=sender.plot at=2,2\nrecord file=rec.json\n");
    assert!(!out.contains("error"), "the second press played: {out}");
    let n2 = second.instants.len();
    println!("instants after two presses into the loop: {n2}");
    assert!(
        n2 <= n1 + 1002,
        "the instants grew past the budget: {n1} after one press, {n2} after two"
    );
}

/// When the loop does not settle, the page must say so — wb play reports a conflict at its cap; the page must
/// not stop early in silence (the third must-never's last clause).
///
/// RED: 1a402e14's `run_crossings` runs the whole 1000-instant budget per input and stops, saying nothing, while
/// `wb play` reports a conflict at its own cap. The commit's comment documents the asymmetry but does not fix it.
#[test]
fn red_probe_a_feedback_loop_that_does_not_settle_says_so() {
    let text = looped();
    let mut cap = Captured::new(SENDER_LOOP, RECEIVER_LOOP, &text);
    let (out, record) = cap.run_for_record("press view=sender.plot at=1,1\nrecord file=rec.json\n");
    assert!(!out.contains("error"), "the press played: {out}");
    let capped = record.instants.len() >= 1001;
    println!(
        "the loop's record holds {} instants; the batch says: {}",
        record.instants.len(),
        out.replace('\n', " | ")
    );
    let said = ["conflict", "loop", "settle", "budget", "cap", "pending"]
        .iter()
        .any(|w| out.to_lowercase().contains(w));
    assert!(
        !capped || said,
        "the loop did not settle — the press ran the whole crossing budget ({}) — and the page said nothing: {}",
        record.instants.len(),
        out.replace('\n', " | ")
    );
}

/// The page says so on the press that ran the loop out of its budget: the press's own answer carries a
/// warn row naming the wires that carry the loop and saying it did not settle within its cap, and the
/// press is not failed (the crossings stay pending, as they were before).
#[test]
fn the_page_warns_on_the_press_that_ran_the_loop_out_of_its_budget() {
    let text = looped();
    let mut cap = Captured::new(SENDER_LOOP, RECEIVER_LOOP, &text);
    let (out, record) = cap.run_for_record("press view=sender.plot at=1,1\nrecord file=rec.json\n");
    assert!(!out.contains("error"), "the press played: {out}");
    assert!(
        record.instants.len() >= 1001,
        "the loop ran the whole crossing budget: {} instants",
        record.instants.len()
    );
    assert!(out.contains("warn"), "the press answered with a warn row: {out}");
    for wire in [
        "sender.out.pong",
        "receiver.in.pong",
        "receiver.out.back",
        "sender.in.again",
    ] {
        assert!(out.contains(wire), "the warn names the loop's wire `{wire}`: {out}");
    }
    assert!(
        out.to_lowercase().contains("settle"),
        "the warn says the loop did not settle: {out}"
    );
    assert!(
        out.contains("1,000") || out.contains("1000"),
        "the warn names the cap: {out}"
    );
}

/// The loop stays in the page's Diagnostics list, where the page already shows a run's problems: the
/// `diagnostics` verb lists it, naming the wires; a warning does not fail the verb.
#[test]
fn the_diagnostics_list_carries_the_unsettled_loop() {
    let text = looped();
    let mut cap = Captured::new(SENDER_LOOP, RECEIVER_LOOP, &text);
    cap.run("press view=sender.plot at=1,1\n");
    let out = cap.run("diagnostics\n");
    assert!(out.contains("WB010"), "the Diagnostics list carries the loop: {out}");
    assert!(
        out.contains("sender.out.pong") && out.contains("receiver.out.back"),
        "the row names the loop's wires: {out}"
    );
    assert!(!out.contains("error"), "a warning does not fail `diagnostics`: {out}");
}

/// The receiver that answers up to a count: every Pong it reads goes back as a Ping until it has
/// answered `limit` times, so the loop settles after a bounded number of crossings. The fixture's loop
/// answers forever; this one is the cap's both sides (measured: each answer adds two crossings, so the
/// 500th answer settles at the 1,000-instant budget exactly and the 501st leaves one instant pending).
fn receiver_limit(limit: usize) -> String {
    format!(
        r#"bench 1
use sender {{ Pong, Ping }}

export builder Receiver {{}}

record State {{ heard: int = 0, answered: int = 0 }}

pub language Receiver {{
  fn clock(p: Receiver) -> Clock {{ return .demand }}
  fn init(p: Receiver) -> State {{ return State(heard: 0, answered: 0) }}
  fn step(st: inout State, p: Receiver, pong: [Pong last 1], back: inout [Ping max 4]) {{
    for x in pong {{
      st.heard = x.n
      if st.answered < {limit} {{
        st.answered = st.answered + 1
        back.push(Ping(n: x.n))
      }}
    }}
  }}
  fn text(st: State, p: Receiver) -> String {{ return "receiver heard {{st.heard}}" }}
}}
"#
    )
}

/// A loop that settles within its budget is silent: its crossings all run and nothing stays pending.
#[test]
fn a_loop_that_settles_within_its_cap_says_nothing() {
    let text = looped();
    let mut cap = Captured::new(SENDER_LOOP, &receiver_limit(498), &text);
    let (out, record) = cap.run_for_record("press view=sender.plot at=1,1\nrecord file=rec.json\n");
    assert!(!out.contains("error"), "the press played: {out}");
    assert_eq!(record.instants.len(), 999, "the loop settled within the budget");
    assert!(!out.contains("warn"), "a settled loop is not told of: {out}");
    let diags = cap.run("diagnostics\n");
    assert!(
        !diags.contains("WB010"),
        "a settled loop is not in the Diagnostics list: {diags}"
    );
}

/// A loop whose crossings fill the budget exactly is silent, as `wb play` is silent at its cap: the 1,000th
/// crossing is the last one the budget runs, and nothing stays pending.
#[test]
fn a_loop_that_settles_exactly_at_the_cap_says_nothing() {
    let text = looped();
    let mut cap = Captured::new(SENDER_LOOP, &receiver_limit(499), &text);
    let (out, record) = cap.run_for_record("press view=sender.plot at=1,1\nrecord file=rec.json\n");
    assert!(!out.contains("error"), "the press played: {out}");
    assert_eq!(record.instants.len(), 1001, "the loop settled at the cap exactly");
    assert!(!out.contains("warn"), "a loop settled at the cap is not told of: {out}");
}

/// A loop that settles one instant past the cap is told of: the budget ran out with a crossing due, so the
/// warn names it — the press still plays (`ok`), and the crossings the budget ran are in the record.
#[test]
fn a_loop_that_settles_one_past_the_cap_is_told_of() {
    let text = looped();
    let mut cap = Captured::new(SENDER_LOOP, &receiver_limit(500), &text);
    let (out, record) = cap.run_for_record("press view=sender.plot at=1,1\nrecord file=rec.json\n");
    assert!(!out.contains("error"), "the press played: {out}");
    assert!(
        out.contains("warn"),
        "the budget ran out with a crossing due, so the press is told of it: {out}"
    );
    assert_eq!(
        record.instants.len(),
        1002,
        "the crossings the budget ran are in the record"
    );
}

/// The pending crossing of an unsettled loop runs on the next input, with its own crossings: the next press's
/// record grows by it plus the second press's two crossings.
#[test]
fn the_pending_crossing_of_an_unsettled_loop_runs_on_the_next_input() {
    let text = looped();
    let mut cap = Captured::new(SENDER_LOOP, &receiver_limit(501), &text);
    let (out, record) = cap.run_for_record("press view=sender.plot at=1,1\nrecord file=rec.json\n");
    assert!(out.contains("warn"), "the press is told of the unsettled loop: {out}");
    let (_, second) = cap.run_for_record("press view=sender.plot at=2,2\nrecord file=rec.json\n");
    assert_eq!(
        second.instants.len(),
        record.instants.len() + 3,
        "the pending crossing ran on the next input, with its own crossings"
    );
}

/// A second press into the same unsettled loop warns again: each press that runs the budget out says so.
#[test]
fn a_second_press_into_the_unsettled_loop_warns_again() {
    let text = looped();
    let mut cap = Captured::new(SENDER_LOOP, RECEIVER_LOOP, &text);
    let one = cap.run("press view=sender.plot at=1,1\n");
    let two = cap.run("press view=sender.plot at=2,2\n");
    assert!(one.contains("warn"), "the first press warned: {one}");
    assert!(two.contains("warn"), "the second press warned: {two}");
}

/// One input's record crosses once: the receiver takes exactly one step per press (plus the open instant),
/// neither twice (delivered twice) nor never (lost).
#[test]
fn a_delayed_record_crosses_once_per_input() {
    let text = plain();
    let mut cap = Captured::new(SENDER, RECEIVER, &text);
    let (out, open) = cap.run_for_record("record file=rec.json\n");
    assert!(!out.contains("error"), "the record was written: {out}");
    let heard0 = steps_of(&open, "receiver");
    println!("receiver steps at open: {heard0}");
    assert_eq!(heard0, 1, "the open instant steps every part once");
    let out = cap.run("press view=sender.plot at=1,1\n");
    assert!(!out.contains("error"), "the press played: {out}");
    let (out, one) = cap.run_for_record("record file=rec.json\n");
    assert!(!out.contains("error"), "the record was written: {out}");
    assert_eq!(
        steps_of(&one, "receiver"),
        heard0 + 1,
        "one press crossed the wire once, not twice"
    );
    let out = cap.run("press view=sender.plot at=2,2\n");
    assert!(!out.contains("error"), "the press played: {out}");
    let (out, two) = cap.run_for_record("record file=rec.json\n");
    assert!(!out.contains("error"), "the record was written: {out}");
    assert_eq!(steps_of(&two, "receiver"), heard0 + 2, "each press crosses once");
    let heard = cap.page.run().bench().expect("the bench").part_state_json("receiver");
    println!("the receiver's state after two presses: {heard:?}");
}
