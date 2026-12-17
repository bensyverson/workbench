//! A workbench run that took an edit replays to the same hashes (leaf `7CcCLY`). A Control's `last` input a rebuild
//! derived the state anew for is played again into the run by the page (`LiveBench::replay_picks`), and `wb run`'s
//! `edit` goes through that path; the record it writes must replay with `wb play --replay`.

use super::play::{all, code, dir, out, put, wb};
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use wb_package::hash_bytes;

/// Two `last` number Controls on a demand part; the state holds each one's value.
const PACKAGE: &str = "bench 1
use view { Node, View, el, text }

record Num { value: f64 in 0...9 = 1 }
record State { gain: f64, other: f64 }
export builder Reader { k: int in 0...9 = 1 }
pub language Reader {
  fn clock(p: Reader) -> Clock { return .demand }
  fn init(p: Reader) -> State { return State(gain: 0, other: 0) }
  fn step(st: inout State, p: Reader, gain: [Num last 1], other: [Num last 1]) {
    for g in gain { st.gain = g.value }
    for o in other { st.other = o.value }
  }
  fn text(st: State, p: Reader) -> String { return \"gain {st.gain} other {st.other}\" }
}
pub ui Reader {
  control gain = .number(shows: (st) => st.gain)
  control other = .number(shows: (st) => st.other)
  fn board(st: State, p: Reader, v: View) -> Node { return el(.div, .(), [text(\"g{st.gain} o{st.other}\")]) }
}
";

const WORKBENCH: &str = "bench 1
use workbench { Workbench }
use rd { Reader }
let a = Reader().k(1)
pub let w = Workbench()
  .part(a)
  .show(.column(items: [(3, a.view.board), (1, .controls)]))
";

/// Runs `script` under `wb run` on the workbench in `name`'s folder, then replays the record it wrote: the output of
/// the replay.
fn run_then_replay(name: &str, script: &str) -> std::process::Output {
    let d = dir(name);
    put(&d.join("packages/rd/rd.bench"), PACKAGE);
    put(
        &d.join("packages/rd/wb-package.json"),
        &format!(
            "{{\"name\": \"rd\", \"version\": \"1.0.0\", \"modules\": [\"rd.bench\"], \"files\": {{\"rd.bench\": \"{}\"}}}}",
            hash_bytes(PACKAGE.as_bytes())
        ),
    );
    let file = put(&d.join("w.bench"), WORKBENCH);
    play_script(&d, &file, script)
}

/// Runs `script` under `wb run` on `file`, in `d`, then replays the record it wrote.
fn play_script(d: &Path, file: &str, script: &str) -> std::process::Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_wb"))
        .args(["run", file, "--out"])
        .arg(d.join("out"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("run wb");
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(script.as_bytes())
        .expect("write");
    let ran = child.wait_with_output().expect("wb ends");
    assert_eq!(code(&ran), 0, "the script ran: {}", all(&ran));
    wb(&["play", file, "--replay", &d.join("out/r.json").to_string_lossy()])
}

const EDIT: &str = "edit file=w.bench find=\"Reader().k(1)\" with=\"Reader().k(2)\"\n";

/// The same workbench with a second demand part: one edit rebuilds both parts, each holding a pick.
const TWO_PARTS: &str = "bench 1
use workbench { Workbench }
use rd { Reader }
let a = Reader().k(1)
let b = Reader().k(3)
pub let w = Workbench()
  .part(a)
  .part(b)
  .show(.column(items: [(3, a.view.board), (1, .controls)]))
";

/// As `run_then_replay`, on the two-part workbench.
fn run_then_replay_two(name: &str, script: &str) -> std::process::Output {
    let d = dir(name);
    put(&d.join("packages/rd/rd.bench"), PACKAGE);
    put(
        &d.join("packages/rd/wb-package.json"),
        &format!(
            "{{\"name\": \"rd\", \"version\": \"1.0.0\", \"modules\": [\"rd.bench\"], \"files\": {{\"rd.bench\": \"{}\"}}}}",
            hash_bytes(PACKAGE.as_bytes())
        ),
    );
    play_script(&d, &put(&d.join("w.bench"), TWO_PARTS), script)
}

/// The falsifier of the probe: with no edit, and with the pick played again after the edit, the same replay matches, so
/// the replay path and the comparison can show a match.
#[test]
fn a_run_with_no_edit_or_with_the_pick_played_after_it_replays() {
    let plain = run_then_replay(
        "replay-picks-plain",
        "control name=a.gain value=3\ncontrol name=a.other value=5\nrecord file=r.json\n",
    );
    assert_eq!(code(&plain), 0, "{}", all(&plain));
    let again = run_then_replay(
        "replay-picks-again",
        &format!(
            "control name=a.gain value=3\n{EDIT}control name=a.gain value=3\ncontrol name=a.other value=5\nrecord file=r.json\n"
        ),
    );
    assert_eq!(code(&again), 0, "{}", all(&again));
    assert!(out(&again).contains("same part hashes"), "{}", out(&again));
}

/// The pick before an edit that runs `init` again is played into the run again unlogged, so the log alone does not hold
/// it and the replay's state at the next input lacks it.
#[test]
fn red_probe_replay_across_an_edit_keeps_a_last_pick() {
    let r = run_then_replay(
        "replay-picks-across-edit",
        &format!("control name=a.gain value=3\n{EDIT}control name=a.other value=5\nrecord file=r.json\n"),
    );
    assert_eq!(code(&r), 0, "{}", all(&r));
    assert!(out(&r).contains("same part hashes"), "{}", out(&r));
}

/// Two demand parts of one package, each holding a pick before an edit of the package file rebuilds both:
/// the replay keeps both picks.
#[test]
fn a_replay_across_a_package_edit_keeps_a_last_pick_on_each_of_two_demand_parts() {
    let r = run_then_replay_two(
        "replay-picks-across-package-edit-two",
        "control name=a.gain value=3\ncontrol name=b.gain value=4\nedit file=rd/rd.bench find=\"k: int in 0...9 = 1\" with=\"k: int in 0...9 = 2\"\ncontrol name=a.other value=5\ncontrol name=b.other value=6\nrecord file=r.json\n",
    );
    assert_eq!(code(&r), 0, "{}", all(&r));
    assert!(out(&r).contains("same part hashes"), "{}", out(&r));
}

/// The restore is the run's last step when nothing follows the edit: the record's final hash is still the replay's.
#[test]
fn a_replay_of_a_run_that_ends_at_the_edit_matches() {
    let r = run_then_replay(
        "replay-picks-edit-last",
        &format!("control name=a.gain value=3\n{EDIT}record file=r.json\n"),
    );
    assert_eq!(code(&r), 0, "{}", all(&r));
    assert!(out(&r).contains("same part hashes"), "{}", out(&r));
}

/// A part that sends a number down a delayed wire.
const SOURCE: &str = "bench 1
export record Num { value: f64 in 0...9 = 1 }
export builder Dial { k: f64 in 0...9 = 1 }
record St { out v: Num }
pub language Dial {
  fn clock(p: Dial) -> Clock { return .demand }
  fn init(p: Dial) -> St { return St(v: Num(value: p.k)) }
  fn step(st: inout St, p: Dial, nudge: [Num max 1]) {
    for n in nudge { st.v = n }
  }
  fn text(st: St, p: Dial) -> String { return \"dial {st.v.value}\" }
}
";

/// The edit rebuilds both parts, so the producer's output crosses the delayed wire a millisecond after the rebuild,
/// into the part that holds the pick: the replay steps it in the order the page did.
#[test]
fn a_replay_keeps_the_order_of_a_pick_and_a_delayed_crossing_at_the_edit() {
    let got = PACKAGE
        .replace("record State { gain: f64, other: f64 }", "record State { gain: f64, other: f64, got: f64, held: f64 }")
        .replace("State(gain: 0, other: 0)", "State(gain: 0, other: 0, got: 0, held: 0)")
        .replace("other: [Num last 1]) {", "other: [Num last 1], got: Num = Num(value: 0)) {\n      if got.value != st.got { st.held = st.gain }\n      st.got = got.value");
    let workbench = "bench 1
use workbench { Workbench }
use rd { Reader }
use dial { Dial }
let n: f64 = 1.0
let d = Dial().k(n.clamped())
let a = Reader().k(int(n).clamped())
pub let w = Workbench()
  .part(d)
  .part(a)
  .wire(from: d.out.v, to: a.in.got, delay: true)
  .show(.column(items: [(3, a.view.board), (1, .controls)]))
";
    let edit = "edit file=w.bench find=\"= 1.0\" with=\"= 2.0\"\n";
    let d = dir("replay-picks-delayed");
    for (name, text) in [("rd", got.as_str()), ("dial", SOURCE)] {
        put(&d.join(format!("packages/{name}/{name}.bench")), text);
        put(
            &d.join(format!("packages/{name}/wb-package.json")),
            &format!(
                "{{\"name\": \"{name}\", \"version\": \"1.0.0\", \"modules\": [\"{name}.bench\"], \"files\": {{\"{name}.bench\": \"{}\"}}}}",
                hash_bytes(text.as_bytes())
            ),
        );
    }
    let script = format!("control name=a.gain value=3\n{edit}control name=a.other value=5\nrecord file=r.json\n");
    let r = play_script(&d, &put(&d.join("w.bench"), workbench), &script);
    assert_eq!(code(&r), 0, "{}", all(&r));
    assert!(out(&r).contains("same part hashes"), "{}", out(&r));
}
