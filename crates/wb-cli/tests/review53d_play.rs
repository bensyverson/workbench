//! Reviewer probes (rev53d) for `wb bench play` (commit e675c070).

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const WB: &str = env!("CARGO_BIN_EXE_wb");

fn wb(args: &[&str]) -> Output {
    Command::new(WB).args(args).output().expect("run wb")
}
fn out(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}
fn err(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}
fn code(o: &Output) -> i32 {
    o.status.code().expect("exit code")
}

fn dir(name: &str) -> PathBuf {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR")).join("wb-review53d").join(name);
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("mkdir");
    d
}

fn put(path: &Path, text: &str) -> String {
    std::fs::write(path, text).expect("write");
    path.to_string_lossy().into_owned()
}

const TICK: &str = r#"bench 1
record Note { pitch: int }
pub builder B { x: int = 0 }
record State { out n: int }
pub language B {
  fn clock(p: B) -> Clock { return .tick(seconds: 0.5) }
  fn init(p: B) -> State { return State(n: 0) }
  fn step(st: inout State, p: B, notes: [Note max 2]) { st.n += 1 }
}
pub let b = B()
"#;

#[test]
fn probe_until_edge_values_are_refused_with_usage_not_a_panic() {
    let d = dir("until");
    let f = put(&d.join("t.bench"), TICK);
    for bad in ["-1", "nan", "inf", "1e400", "", "1/0", "-0.5", "0x10"] {
        let o = wb(&["bench", "play", &f, "--program", "b", "--until", bad]);
        assert!(
            code(&o) == 2 || code(&o) == 1,
            "--until {bad:?}: exit {} {} {}",
            code(&o),
            out(&o),
            err(&o)
        );
        assert!(!err(&o).contains("panicked"), "--until {bad:?}: {}", err(&o));
    }
}

#[test]
fn probe_a_flag_value_that_is_another_flag_is_not_swallowed() {
    let d = dir("swallow");
    let f = put(&d.join("t.bench"), TICK);
    let rec = d.join("--json");
    let o = wb(&[
        "bench",
        "play",
        &f,
        "--program",
        "b",
        "--until",
        "1",
        "--record",
        "--json",
    ]);
    // `--record --json` wrote a record into a file named `--json` and printed text.
    let wrote = Path::new("--json").exists();
    let _ = std::fs::remove_file("--json");
    let _ = rec;
    assert!(
        code(&o) != 0 || !wrote,
        "`--record` took `--json` as its path: exit {} out {}",
        code(&o),
        out(&o)
    );
}

#[test]
fn probe_play_then_replay_roundtrip_on_a_tick_clock() {
    let d = dir("roundtrip");
    let f = put(&d.join("t.bench"), TICK);
    let rec = d.join("rec.json").to_string_lossy().into_owned();
    let o = wb(&["bench", "play", &f, "--program", "b", "--until", "3", "--record", &rec]);
    assert_eq!(code(&o), 0, "{} {}", out(&o), err(&o));
    let o = wb(&["bench", "play", &f, "--replay", &rec]);
    assert_eq!(code(&o), 0, "{} {}", out(&o), err(&o));
}

#[test]
fn probe_replay_of_a_forged_far_future_t_ends() {
    let d = dir("forged");
    let f = put(&d.join("t.bench"), TICK);
    let rec = d.join("rec.json").to_string_lossy().into_owned();
    let o = wb(&["bench", "play", &f, "--program", "b", "--until", "2", "--record", &rec]);
    assert_eq!(code(&o), 0);
    let text = std::fs::read_to_string(&rec).unwrap();
    let forged = text.replace("\"T\":\"2/1\",\"format\"", "\"T\":\"9000000000000/1\",\"format\"");
    assert_ne!(forged, text);
    let rec2 = put(&d.join("rec2.json"), &forged);
    let o = wb(&["bench", "play", &f, "--replay", &rec2]);
    assert_eq!(code(&o), 1, "{} {}", out(&o), err(&o));
}

#[test]
fn probe_json_last_marks_hidden_steps() {
    let d = dir("last");
    let f = put(&d.join("t.bench"), TICK);
    let o = wb(&[
        "bench",
        "play",
        &f,
        "--program",
        "b",
        "--until",
        "3",
        "--last",
        "--json",
    ]);
    assert_eq!(code(&o), 0);
    let s = out(&o);
    assert!(s.contains("stepCount\":7"), "{s}");
}
