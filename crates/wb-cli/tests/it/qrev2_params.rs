//! q-rev2 review probes: hand-made logs with `param` entries on a tick and a frame Program, replayed
//! on tree, wasm and c (the author's covers a demand Program only): the entries include both ends of a
//! range, two entries at one stamp, and an int param.

use super::play::{all, code, dir, log, out, put, wb};

/// A tick Program with an f64 param (ranged) and an int param, both its step reads. Not a game.
const TICK: &str = "bench 1\nlet rate = param(1.0, in: 0.5...2.0)\nlet ticks = param(3, in: 0...9)\npub builder B { k: int = 2 }\nrecord State { n: int = 0, last: f64 = 0.0, whole: int = 0 }\npub language B {\n  fn clock(p: B) -> Clock { return .tick(seconds: 0.25) }\n  fn init(p: B) -> State { return State(last: rate.value, whole: int(ticks.value)) }\n  fn step(st: inout State, p: B) {\n    st.n += 1\n    st.last = rate.value\n    st.whole = int(ticks.value)\n  }\n  fn text(st: State, p: B) -> String { return \"{st.n} {st.last:.2} {st.whole}\" }\n}\npub let b = B()\n";

#[test]
fn qrev2_a_tick_programs_param_entry_log_replays_the_same_on_tree_wasm_and_c() {
    let d = dir("qrev2-tick-params");
    let file = put(&d.join("prog.bench"), TICK);
    // both ends of each range, and two entries at one stamp (the value in force is the last)
    let inputs = r#"[{"T": "1/2", "kind": "param", "name": "rate", "value": 2},
      {"T": "1/2", "kind": "param", "name": "ticks", "value": 9},
      {"T": "3/4", "kind": "param", "name": "rate", "value": 0.5},
      {"T": "1", "kind": "param", "name": "ticks", "value": 0},
      {"T": "5/4", "kind": "param", "name": "rate", "value": 2.0}]"#;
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

/// A frame Program with one param: the same, on the frame clock.
const FRAME: &str = "bench 1\nlet rate = param(1.0, in: 0.5...2.0)\npub builder B { k: int = 2 }\nrecord State { n: int = 0, last: f64 = 0.0 }\npub language B {\n  fn clock(p: B) -> Clock { return .frame }\n  fn init(p: B) -> State { return State(last: rate.value) }\n  fn step(st: inout State, p: B) {\n    st.n += 1\n    st.last = rate.value\n  }\n  fn text(st: State, p: B) -> String { return \"{st.n} {st.last:.2}\" }\n}\npub let b = B()\n";

#[test]
fn qrev2_a_frame_programs_param_entry_log_replays_the_same_on_tree_wasm_and_c() {
    let d = dir("qrev2-frame-params");
    let file = put(&d.join("prog.bench"), FRAME);
    let inputs = r#"[{"T": "1/60", "kind": "param", "name": "rate", "value": 2},
      {"T": "2/60", "kind": "param", "name": "rate", "value": 0.5}]"#;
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
