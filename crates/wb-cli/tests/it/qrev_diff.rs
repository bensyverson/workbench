//! q-rev review probes: target entries through every engine, and the page's put-back-before-crossings
//! order against wb-run's replay order in a workbench.

use super::play::{all, code, dir, log, out, put, wb};
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use wb_package::hash_bytes;

const PROG: &str = "bench 1\npub builder Dial { k: int in 1...9 = 3 }\nrecord Poke { n: int }\nrecord State { total: int = 0, last: int = 0 }\npub language Dial {\n  fn clock(p: Dial) -> Clock { return .demand }\n  fn init(p: Dial) -> State { return State(total: 0, last: 0) }\n  fn step(st: inout State, p: Dial, poke: [Poke max 4]) {\n    for x in poke { st.total += x.n + p.k }\n    st.last = p.k\n  }\n  fn text(st: State, p: Dial) -> String { return \"t{st.total} k{st.last}\" }\n}\npub let d = Dial()\n";

/// Two `last` number Controls on a demand part (as replay_picks.rs has it).
const PACKAGE: &str = "bench 1\nuse view { Node, View, el, text }\n\nrecord Num { value: f64 in 0...9 = 1 }\nrecord State { gain: f64, other: f64 }\nexport builder Reader { k: int in 0...9 = 1 }\npub language Reader {\n  fn clock(p: Reader) -> Clock { return .demand }\n  fn init(p: Reader) -> State { return State(gain: 0, other: 0) }\n  fn step(st: inout State, p: Reader, gain: [Num last 1], other: [Num last 1]) {\n    for g in gain { st.gain = g.value }\n    for o in other { st.other = o.value }\n  }\n  fn text(st: State, p: Reader) -> String { return \"gain {st.gain} other {st.other}\" }\n}\npub ui Reader {\n  control gain = .number(shows: (st) => st.gain)\n  control other = .number(shows: (st) => st.other)\n  fn board(st: State, p: Reader, v: View) -> Node { return el(.div, .(), [text(\"g{st.gain} o{st.other}\")]) }\n}\n";

/// A part that sends a number down a wire (as replay_picks.rs has it).
const SOURCE: &str = "bench 1\nexport record Num { value: f64 in 0...9 = 1 }\nexport builder Dial { k: f64 in 0...9 = 1 }\nrecord St { out v: Num }\npub language Dial {\n  fn clock(p: Dial) -> Clock { return .demand }\n  fn init(p: Dial) -> St { return St(v: Num(value: p.k)) }\n  fn step(st: inout St, p: Dial, nudge: [Num max 1]) {\n    for n in nudge { st.v = n }\n  }\n  fn text(st: St, p: Dial) -> String { return \"dial {st.v.value}\" }\n}\n";

/// Runs `script` under `wb run` on `file`, in `d`, then replays the record it wrote (as replay_picks.rs has it).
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

/// Plays `inputs` on `prog.bench`, records on tree, replays the record on every engine, and
/// prints every disagreement between engines.
#[test]
fn qrev_a_target_entry_log_replays_the_same_on_tree_wasm_and_c() {
    let d = dir("qrev-diff-target");
    let file = put(&d.join("prog.bench"), PROG);
    let inputs = r#"[{"T": "1/10", "kind": "target", "name": "k", "value": 7},
      {"T": "2/10", "kind": "event", "name": "poke", "value": {"n": 1}},
      {"T": "3/10", "kind": "target", "name": "k", "value": 2},
      {"T": "4/10", "kind": "event", "name": "poke", "value": {"n": 2}}]"#;
    let l = put(&d.join("log.json"), &log("d", 0, inputs));
    let rec = put(&d.join("r.json"), "");
    let made = wb(&["bench", "play", &file, &l, "--hash-every", "step", "--record", &rec]);
    assert_eq!(code(&made), 0, "the record was made: {}", all(&made));
    let mut seen: Vec<(String, i32, String)> = Vec::new();
    for engine in ["tree", "wasm", "c"] {
        let o = wb(&["bench", "play", &file, "--replay", &rec, "--engine", engine]);
        seen.push((engine.to_string(), code(&o), out(&o)));
    }
    let (base_engine, base_code, base_out) = seen[0].clone();
    for (engine, c, o) in &seen {
        if *c != base_code || *o != base_out {
            println!("DISAGREEMENT {engine} vs {base_engine}:");
            println!("  {engine}: code {c}\n{o}");
            println!("  {base_engine}: code {base_code}\n{base_out}");
        }
    }
    for (engine, c, _) in &seen {
        assert_eq!(*c, 0, "{engine} replay failed");
    }
}

/// q-rev: the delayed-crossing workbench, but the wire is UNDELAYED: the rebuilt producer's output
/// crosses at the rebuild instant; the page puts the pick back before the edit's crossings
/// (197b424a), wb-run's replay after the instant (flow.rs `put_back`).
#[test]
fn qrev_a_pick_and_an_undelayed_crossing_at_the_edit_keep_the_order() {
    let got = PACKAGE
        .replace("record State { gain: f64, other: f64 }", "record State { gain: f64, other: f64, got: f64, held: f64 }")
        .replace("State(gain: 0, other: 0)", "State(gain: 0, other: 0, got: 0, held: 0)")
        .replace("other: [Num last 1]) {", "other: [Num last 1], got: Num = Num(value: 0)) {\n      if got.value != st.got { st.held = st.gain }\n      st.got = got.value");
    let workbench = "bench 1\nuse workbench { Workbench }\nuse rd { Reader }\nuse dial { Dial }\nlet n: f64 = 1.0\nlet d = Dial().k(n.clamped())\nlet a = Reader().k(int(n).clamped())\npub let w = Workbench()\n  .part(d)\n  .part(a)\n  .wire(from: d.out.v, to: a.in.got)\n  .show(.column(items: [(3, a.view.board), (1, .controls)]))\n";
    let edit = "edit file=w.bench find=\"= 1.0\" with=\"= 2.0\"\n";
    let d = dir("qrev-undelayed-crossing");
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

/// q-rev: same workbench, but the consumer's step ACCUMULATES the pick (st.total += g.value), so a
/// double put-back in the live run (the page's replay_picks, then wb-run's put_back as the rebuild
/// entry passes a live instant) shows as a state a single put-back in the replay cannot match.
#[test]
fn qrev_an_accumulating_step_at_the_edit_does_not_double_count_the_pick() {
    let acc = PACKAGE
        .replace(
            "record State { gain: f64, other: f64 }",
            "record State { gain: f64, other: f64, total: f64 }",
        )
        .replace("State(gain: 0, other: 0)", "State(gain: 0, other: 0, total: 0)")
        .replace(
            "for g in gain { st.gain = g.value }",
            "for g in gain { st.gain = g.value }\n    for g in gain { st.total += g.value }",
        );
    let workbench = "bench 1\nuse workbench { Workbench }\nuse rd { Reader }\nlet a = Reader().k(1)\npub let w = Workbench()\n  .part(a)\n  .show(.column(items: [(3, a.view.board), (1, .controls)]))\n";
    let edit = "edit file=w.bench find=\"Reader().k(1)\" with=\"Reader().k(2)\"\n";
    let d = dir("qrev-accumulating-edit");
    put(&d.join("packages/rd/rd.bench"), &acc);
    put(
        &d.join("packages/rd/wb-package.json"),
        &format!(
            "{{\"name\": \"rd\", \"version\": \"1.0.0\", \"modules\": [\"rd.bench\"], \"files\": {{\"rd.bench\": \"{}\"}}}}",
            hash_bytes(acc.as_bytes())
        ),
    );
    let script = format!("control name=a.gain value=3\n{edit}control name=a.other value=5\nrecord file=r.json\n");
    let r = play_script(&d, &put(&d.join("w.bench"), workbench), &script);
    assert_eq!(code(&r), 0, "{}", all(&r));
    assert!(out(&r).contains("same part hashes"), "{}", out(&r));
}

/// q-rev: a workbench record whose log holds target entries (addressed `<part>.<place>`) replays
/// the same on tree, wasm and c.
#[test]
fn qrev_a_workbench_target_entry_log_replays_the_same_on_tree_wasm_and_c() {
    let d = dir("qrev-diff-workbench");
    let pkg = "bench 1\nuse view { Node, View, el, text }\n\nexport builder Dial { k: int in 1...9 = 3 }\nrecord Poke { n: int }\nrecord St { total: int = 0 }\npub language Dial {\n  fn clock(p: Dial) -> Clock { return .demand }\n  fn init(p: Dial) -> St { return St(total: 0) }\n  fn step(st: inout St, p: Dial, poke: [Poke max 4]) {\n    for x in poke { st.total += x.n + p.k }\n  }\n  fn text(st: St, p: Dial) -> String { return \"t{st.total}\" }\n}\npub ui Dial {\n  fn board(st: St, p: Dial, v: View) -> Node { return el(.div, .(), [text(\"t{st.total}\")]) }\n}\n";
    put(&d.join("packages/dial/dial.bench"), pkg);
    put(
        &d.join("packages/dial/wb-package.json"),
        &format!(
            r#"{{"name": "dial", "version": "1.0.0", "modules": ["dial.bench"], "files": {{"dial.bench": "{}"}}}}"#,
            hash_bytes(pkg.as_bytes())
        ),
    );
    let file = put(
        &d.join("w.bench"),
        "bench 1\nuse workbench { Workbench }\nuse dial { Dial }\nlet d = Dial()\npub let w = Workbench().part(d).show(.column(items: [(3, d.view.board), (1, .controls)]))\n",
    );
    let inputs = r#"[{"T": "1/10", "kind": "target", "name": "d.k", "value": 7},
      {"T": "2/10", "kind": "event", "name": "d.poke", "value": {"n": 1}},
      {"T": "3/10", "kind": "target", "name": "d.k", "value": 2},
      {"T": "4/10", "kind": "event", "name": "d.poke", "value": {"n": 2}}]"#;
    let doc = format!(r#"{{"format": "wb-run-log", "program": "w", "seed": 0, "inputs": {inputs}}}"#);
    let l = put(&d.join("log.json"), &doc);
    let rec = put(&d.join("r.json"), "");
    let made = wb(&["play", &file, &l, "--hash-every", "step", "--record", &rec]);
    assert_eq!(code(&made), 0, "the record was made: {}", all(&made));
    let mut seen: Vec<(String, i32, String)> = Vec::new();
    for engine in ["tree", "wasm", "c"] {
        let o = wb(&["play", &file, "--replay", &rec, "--engine", engine]);
        seen.push((engine.to_string(), code(&o), out(&o)));
    }
    let (base_engine, base_code, base_out) = seen[0].clone();
    for (engine, c, o) in &seen {
        if *c != base_code || *o != base_out {
            println!("DISAGREEMENT {engine} vs {base_engine}:");
            println!("  {engine}: code {c}\n{o}");
            println!("  {base_engine}: code {base_code}\n{base_out}");
        }
    }
    for (engine, c, _) in &seen {
        assert_eq!(*c, 0, "{engine} replay failed");
    }
}

/// q-rev: the record a page run with an edit writes replays on tree, wasm and c too (the existing
/// tests replay it on tree only): the rebuild and the `replayed` picks cross engines.
#[test]
fn qrev_an_edit_record_replays_on_tree_wasm_and_c() {
    let acc = PACKAGE
        .replace(
            "record State { gain: f64, other: f64 }",
            "record State { gain: f64, other: f64, total: f64 }",
        )
        .replace("State(gain: 0, other: 0)", "State(gain: 0, other: 0, total: 0)")
        .replace(
            "for g in gain { st.gain = g.value }",
            "for g in gain { st.gain = g.value }\n    for g in gain { st.total += g.value }",
        );
    let workbench = "bench 1\nuse workbench { Workbench }\nuse rd { Reader }\nlet a = Reader().k(1)\npub let w = Workbench()\n  .part(a)\n  .show(.column(items: [(3, a.view.board), (1, .controls)]))\n";
    let edit = "edit file=w.bench find=\"Reader().k(1)\" with=\"Reader().k(2)\"\n";
    let d = dir("qrev-edit-cross-engine");
    put(&d.join("packages/rd/rd.bench"), &acc);
    put(
        &d.join("packages/rd/wb-package.json"),
        &format!(
            "{{\"name\": \"rd\", \"version\": \"1.0.0\", \"modules\": [\"rd.bench\"], \"files\": {{\"rd.bench\": \"{}\"}}}}",
            hash_bytes(acc.as_bytes())
        ),
    );
    let file = put(&d.join("w.bench"), workbench);
    let script = format!("control name=a.gain value=3\n{edit}control name=a.other value=5\nrecord file=r.json\n");
    let mut child = Command::new(env!("CARGO_BIN_EXE_wb"))
        .args(["run", &file, "--out"])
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
    let rec = d.join("out/r.json");
    let mut seen: Vec<(String, i32, String)> = Vec::new();
    for engine in ["tree", "wasm", "c"] {
        let o = wb(&["play", &file, "--replay", &rec.to_string_lossy(), "--engine", engine]);
        seen.push((engine.to_string(), code(&o), out(&o)));
    }
    let (base_engine, base_code, base_out) = seen[0].clone();
    for (engine, c, o) in &seen {
        if *c != base_code || *o != base_out {
            println!("DISAGREEMENT {engine} vs {base_engine}:");
            println!("  {engine}: code {c}\n{o}");
            println!("  {base_engine}: code {base_code}\n{base_out}");
        }
    }
    for (engine, c, _) in &seen {
        assert_eq!(*c, 0, "{engine} replay failed");
    }
}

/// A stepped Program with a param its builder holds and the step reads, and a second param a
/// constant reads (so the export leaves it out, and the record still lists it). Not a game.
const PARAMS: &str = "bench 1\nlet gain = param(1.0, in: 0.0...10.0)\nlet speed = param(10.0, in: 0.0...100.0)\nlet doubled: f64 = speed.value * 2.0\npub builder B { g: Param<f64> }\nrecord Poke { n: int }\nrecord State { total: f64 = 0.0 }\npub language B {\n  fn clock(p: B) -> Clock { return .demand }\n  fn init(p: B) -> State { return State(total: doubled) }\n  fn step(st: inout State, p: B, poke: [Poke max 4]) {\n    for q in poke { st.total += p.g.value * f64(q.n) }\n  }\n  fn text(st: State, p: B) -> String { return \"{st.total}\" }\n}\npub let b = B().g(gain)\n";

/// Leaf wyPlxM: the same hand-made log with `param` entries is recorded on tree, then replayed on
/// tree, wasm and c; any disagreement between the engines is printed, then the test fails on it.
#[test]
fn a_param_entry_log_replays_the_same_on_tree_wasm_and_c() {
    let d = dir("params-diff");
    let file = put(&d.join("prog.bench"), PARAMS);
    let inputs = r#"[{"T": "1/10", "kind": "param", "name": "gain", "value": 5},
      {"T": "2/10", "kind": "event", "name": "poke", "value": {"n": 2}},
      {"T": "3/10", "kind": "param", "name": "gain", "value": 0.1},
      {"T": "4/10", "kind": "event", "name": "poke", "value": {"n": 3}},
      {"T": "5/10", "kind": "param", "name": "gain", "value": 10},
      {"T": "6/10", "kind": "event", "name": "poke", "value": {"n": 1}}]"#;
    let l = put(&d.join("log.json"), &log("b", 0, inputs));
    let rec = put(&d.join("r.json"), "");
    let made = wb(&["bench", "play", &file, &l, "--hash-every", "step", "--record", &rec]);
    assert_eq!(code(&made), 0, "the record was made: {}", all(&made));
    let mut seen: Vec<(String, i32, String)> = Vec::new();
    for engine in ["tree", "wasm", "c"] {
        let o = wb(&["bench", "play", &file, "--replay", &rec, "--engine", engine]);
        seen.push((engine.to_string(), code(&o), out(&o)));
    }
    let (base_engine, base_code, base_out) = seen[0].clone();
    for (engine, c, o) in &seen {
        if *c != base_code || *o != base_out {
            println!("DISAGREEMENT {engine} vs {base_engine}:");
            println!("  {engine}: code {c}\n{o}");
            println!("  {base_engine}: code {base_code}\n{base_out}");
        }
    }
    for (engine, c, _) in &seen {
        assert_eq!(*c, 0, "{engine} replay failed");
    }
}
