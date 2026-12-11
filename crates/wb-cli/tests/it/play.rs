//! `wb bench play`: a Program run from a scripted input log, its record written and replayed,
//! driving the binary. The subject is a stage 2 dogfood leg (the language playground, a demand
//! clock) and small temp programs for a ticking clock, a trap and a package.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use wb_package::hash_bytes;

const WB: &str = env!("CARGO_BIN_EXE_wb");

pub(super) fn wb(args: &[&str]) -> Output {
    Command::new(WB).args(args).output().expect("run wb")
}
pub(super) fn out(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}
pub(super) fn err(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}
pub(super) fn code(o: &Output) -> i32 {
    o.status.code().expect("exit code")
}
pub(super) fn all(o: &Output) -> String {
    format!("{}{}", out(o), err(o))
}

/// The `line:column` (both 1-based) of `marker`'s first occurrence in `text`: how a run's trap
/// row names the source line it is at (leaf q93trap).
pub(super) fn place_of(text: &str, marker: &str) -> String {
    let start = text.find(marker).expect("the marker");
    let line = 1 + text[..start].matches('\n').count();
    let col = start - text[..start].rfind('\n').map_or(0, |i| i + 1);
    format!("{}:{}", line, col + 1)
}

pub(super) fn playground() -> String {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../scripts/bench-pkg-dogfood/legs/langplay-sonnet/playground.bench")
        .to_string_lossy()
        .into_owned()
}

pub(super) fn dir(name: &str) -> PathBuf {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR")).join("wb-play-tests").join(name);
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("mkdir");
    d
}

pub(super) fn put(path: &Path, text: &str) -> String {
    std::fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
    std::fs::write(path, text).expect("write");
    path.to_string_lossy().into_owned()
}

/// A log of the run-log format (`wb-run`'s `RunLog`), `inputs` the JSON text of its array.
pub(super) fn log(program: &str, seed: u32, inputs: &str) -> String {
    format!("{{\"format\": \"wb-run-log\", \"program\": \"{program}\", \"seed\": {seed}, \"inputs\": {inputs}}}")
}

pub(super) const PICK_JSON: &str = r#"[{"T": "1/1", "kind": "event", "name": "pick", "value": {"language": "json", "example": 99}},
  {"T": "3/2", "kind": "event", "name": "select", "value": {"node": 3}}]"#;

fn is_hash(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

/// The 64-hex words in the text, in order.
pub(super) fn hashes(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_ascii_hexdigit())
        .filter(|w| is_hash(w))
        .map(String::from)
        .collect()
}

#[test]
fn a_log_plays_and_prints_init_then_each_step_with_text_outputs_and_hash() {
    let d = dir("pick");
    let l = put(&d.join("log.json"), &log("lisp", 0, PICK_JSON));
    let o = wb(&["bench", "play", &playground(), &l]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    let s = out(&o);
    assert!(
        s.contains("Program `lisp`") && s.contains("clock demand") && s.contains("seed 0"),
        "{s}"
    );
    // init first: its text's first line says lisp, example 2 of 6.
    let init = s.find("init").expect("init row");
    let step1 = s.find("@ 1/1").expect("a row for the step at 1/1");
    let step2 = s.find("@ 3/2").expect("a row for the step at 3/2");
    assert!(init < step1 && step1 < step2, "{s}");
    assert!(s[init..step1].contains("example 2 of 6"), "{s}");
    assert!(s[step1..step2].contains("example 1 of 6"), "{s}");
    assert!(
        s[step1..step2].contains("out ") && s[step1..step2].contains("= \"json\""),
        "{s}"
    );
    assert!(s[step2..].contains("selected: "), "{s}");
    assert_eq!(hashes(&s).len(), 3, "init and two steps: {s}");
    assert!(s.contains("ran to 3/2: 2 steps"), "{s}");
    assert_eq!(err(&o), "");
}

#[test]
fn the_same_log_prints_the_same_bytes_every_time() {
    let d = dir("determinism");
    let l = put(&d.join("log.json"), &log("lisp", 0, PICK_JSON));
    let (a, b) = (
        wb(&["bench", "play", &playground(), &l]),
        wb(&["bench", "play", &playground(), &l]),
    );
    assert_eq!(code(&a), 0, "{}", all(&a));
    assert_eq!(out(&a), out(&b));
}

#[test]
fn json_output_is_one_document_with_init_and_steps() {
    let d = dir("json");
    let l = put(&d.join("log.json"), &log("lisp", 0, PICK_JSON));
    let o = wb(&["bench", "play", &playground(), &l, "--json"]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    let s = out(&o);
    assert_eq!(s.lines().count(), 1, "one line: {s}");
    for key in [
        "\"ok\":true",
        "\"program\":\"lisp\"",
        "\"clock\":\"demand\"",
        "\"init\":{",
        "\"steps\":[",
        "\"T\":\"1/1\"",
        "\"T\":\"3/2\"",
        "\"inputs\":[0]",
        "\"outputs\":{",
        "\"text\":\"",
        "\"stopped\":null",
    ] {
        assert!(s.contains(key), "missing {key} in {s}");
    }
    assert_eq!(hashes(&s).len(), 3, "{s}");
}

#[test]
fn a_record_is_written_and_replays_to_the_same_hashes() {
    let d = dir("record");
    let l = put(&d.join("log.json"), &log("lisp", 7, PICK_JSON));
    let rec = d.join("run.json").to_string_lossy().into_owned();
    let o = wb(&["bench", "play", &playground(), &l, "--record", &rec]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    assert!(out(&o).contains(&format!("wrote {rec}")), "{}", out(&o));
    let text = std::fs::read_to_string(&rec).expect("record written");
    assert!(
        text.contains("\"format\":\"wb-run-record\"") && text.contains("\"seed\":7"),
        "{text}"
    );
    let r = wb(&["bench", "play", &playground(), "--replay", &rec]);
    assert_eq!(code(&r), 0, "{}", all(&r));
    assert!(
        out(&r).contains("replayed") && out(&r).contains("2 steps") && out(&r).contains("same state hashes"),
        "{}",
        out(&r)
    );
    let j = wb(&["bench", "play", &playground(), "--replay", &rec, "--json"]);
    assert_eq!(code(&j), 0);
    assert!(
        out(&j).contains("\"ok\":true") && out(&j).contains("\"diverged\":null") && out(&j).contains("\"steps\":2"),
        "{}",
        out(&j)
    );
}

#[test]
fn a_replay_of_a_record_whose_hash_was_changed_exits_1_and_says_where() {
    let d = dir("diverge");
    let l = put(&d.join("log.json"), &log("lisp", 0, PICK_JSON));
    let rec = d.join("run.json").to_string_lossy().into_owned();
    assert_eq!(code(&wb(&["bench", "play", &playground(), &l, "--record", &rec])), 0);
    let text = std::fs::read_to_string(&rec).unwrap();
    // Canonical JSON sorts its keys, so the steps' hashes come before `init`'s: the first is the step at 1/1.
    let first = hashes(&text)[0].clone();
    let bad = text.replacen(&first, &"0".repeat(64), 1);
    let bad_path = put(&d.join("bad.json"), &bad);
    let r = wb(&["bench", "play", &playground(), "--replay", &bad_path]);
    assert_eq!(code(&r), 1, "{}", all(&r));
    let m = all(&r);
    assert!(m.contains("N005") && m.contains("1/1") && m.contains("diverged"), "{m}");
    let j = wb(&["bench", "play", &playground(), "--replay", &bad_path, "--json"]);
    assert_eq!(code(&j), 1);
    assert!(
        out(&j).contains("\"ok\":false") && out(&j).contains("\"code\":\"N005\""),
        "{}",
        out(&j)
    );
}

#[test]
fn a_replay_of_the_record_against_changed_source_diverges() {
    let d = dir("source-changed");
    let src = std::fs::read_to_string(playground()).unwrap();
    let copy = d.join("legcopy");
    for f in ["playground.bench", "analyze.bench", "langplay.bench"] {
        let from = Path::new(&playground()).with_file_name(f);
        put(&copy.join(f), &std::fs::read_to_string(from).unwrap());
    }
    for f in std::fs::read_dir(Path::new(&playground()).with_file_name("data")).unwrap() {
        let p = f.unwrap().path();
        put(
            &copy.join("data").join(p.file_name().unwrap()),
            &std::fs::read_to_string(&p).unwrap(),
        );
    }
    let entry = copy.join("playground.bench").to_string_lossy().into_owned();
    let l = put(&d.join("log.json"), &log("lisp", 0, PICK_JSON));
    let rec = d.join("run.json").to_string_lossy().into_owned();
    assert_eq!(code(&wb(&["bench", "play", &entry, &l, "--record", &rec])), 0);
    assert!(src.contains("depth"), "leg still has a depth field");
    // The leg's depth default is 12 (its dogfood test); a different default changes init's state.
    let changed = std::fs::read_to_string(&entry).unwrap().replacen("12", "13", 1);
    assert_ne!(
        changed,
        std::fs::read_to_string(&entry).unwrap(),
        "the edit must change the file"
    );
    put(&copy.join("playground.bench"), &changed);
    let r = wb(&["bench", "play", &entry, "--replay", &rec]);
    assert_eq!(code(&r), 1, "{}", all(&r));
    assert!(all(&r).contains("N005"), "{}", all(&r));
}

#[test]
fn with_no_log_the_program_is_named_and_only_init_prints() {
    let o = wb(&["bench", "play", &playground(), "--program", "lisp"]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    let s = out(&o);
    assert!(
        s.contains("init") && s.contains("example 2 of 6") && s.contains("ran to 0/1: 0 steps"),
        "{s}"
    );
    assert_eq!(hashes(&s).len(), 1, "{s}");
}

#[test]
fn with_no_log_and_no_program_name_the_error_lists_the_programs() {
    let o = wb(&["bench", "play", &playground()]);
    assert_eq!(code(&o), 2, "{}", all(&o));
    let m = err(&o);
    assert!(m.contains("--program") && m.contains("lisp"), "{m}");
}

const TICKER: &str = r#"bench 1
union Edit { add(n: int), reset }
pub builder Counter { start: int = 0 }
record State { out total: int, steps: int = 0, out rolled: f64 = 0.0 }
pub language Counter {
  fn clock(p: Counter) -> Clock { return .tick(seconds: 0.5) }
  fn init(p: Counter) -> State { return State(total: p.start) }
  fn step(st: inout State, p: Counter, edits: [Edit max 4], rng: inout Rng) {
    st.steps += 1
    st.rolled = rng.next()
    for e in edits {
      match e {
        .add(n) => { st.total += n }
        .reset => { st.total = 0 }
      }
    }
  }
  fn text(st: State, p: Counter) -> String { return "total {st.total} after {st.steps} steps" }
}
pub let counter = Counter().start(5)
"#;

#[test]
fn a_ticking_program_steps_every_period_up_to_until_and_inputs_apply_at_their_stamp() {
    let d = dir("tick");
    let f = put(&d.join("main.bench"), TICKER);
    let l = put(
        &d.join("log.json"),
        &log(
            "counter",
            1,
            r#"[{"T": "1/2", "kind": "event", "name": "add", "value": {"n": 2}}]"#,
        ),
    );
    let o = wb(&["bench", "play", &f, &l, "--until", "3/2"]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    let s = out(&o);
    assert!(s.contains("clock tick 1/2s"), "{s}");
    for t in ["@ 0/1", "@ 1/2", "@ 1/1", "@ 3/2"] {
        assert!(s.contains(t), "{t} in {s}");
    }
    assert!(
        s.contains("total 5 after 1 steps") && s.contains("total 7 after 2 steps"),
        "{s}"
    );
    assert!(s.contains("ran to 3/2: 4 steps"), "{s}");
    // A decimal --until is read too, and `--last` prints init and only the last step.
    let d2 = wb(&["bench", "play", &f, &l, "--until", "1.5", "--last"]);
    assert_eq!(code(&d2), 0, "{}", all(&d2));
    let s2 = out(&d2);
    assert!(s2.contains("@ 3/2") && !s2.contains("@ 1/1"), "{s2}");
    assert!(s2.contains("ran to 3/2: 4 steps"), "{s2}");
    // A different seed is a different run (`rng` is seeded).
    let l2 = put(&d.join("log2.json"), &log("counter", 2, "[]"));
    let a = wb(&["bench", "play", &f, &l, "--until", "1"]);
    let b = wb(&["bench", "play", &f, &l2, "--until", "1"]);
    assert_ne!(hashes(&out(&a)), hashes(&out(&b)));
}

#[test]
fn until_defaults_to_the_last_input_and_seed_with_a_log_is_refused() {
    let d = dir("until-default");
    let f = put(&d.join("main.bench"), TICKER);
    let l = put(
        &d.join("log.json"),
        &log(
            "counter",
            0,
            r#"[{"T": "1/1", "kind": "event", "name": "reset", "value": null}]"#,
        ),
    );
    let o = wb(&["bench", "play", &f, &l]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    assert!(out(&o).contains("ran to 1/1: 3 steps"), "{}", out(&o));
    let o = wb(&["bench", "play", &f, &l, "--seed", "3"]);
    assert_eq!(code(&o), 2, "{}", all(&o));
    assert!(err(&o).contains("seed") && err(&o).contains("log"), "{}", err(&o));
    let o = wb(&[
        "bench",
        "play",
        &f,
        "--program",
        "counter",
        "--seed",
        "3",
        "--until",
        "1",
    ]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    assert!(out(&o).contains("seed 3"), "{}", out(&o));
}

#[test]
fn an_input_the_program_refuses_exits_1_naming_the_input_and_the_code() {
    let d = dir("refused");
    let l = put(
        &d.join("log.json"),
        &log(
            "lisp",
            0,
            r#"[{"T": "1/1", "kind": "event", "name": "pick", "value": {"language": "cobol", "example": 0}}]"#,
        ),
    );
    let o = wb(&["bench", "play", &playground(), &l]);
    assert_eq!(code(&o), 1, "{}", all(&o));
    let m = err(&o);
    assert!(
        m.contains("N012") && m.contains("input 0") && m.contains("pick") && m.contains("cobol"),
        "{m}"
    );
    let l2 = put(
        &d.join("log2.json"),
        &log(
            "lisp",
            0,
            r#"[{"T": "1/1", "kind": "event", "name": "nope", "value": null}]"#,
        ),
    );
    let o = wb(&["bench", "play", &playground(), &l2]);
    assert_eq!(code(&o), 1);
    assert!(err(&o).contains("N011"), "{}", err(&o));
    let j = wb(&["bench", "play", &playground(), &l2, "--json"]);
    assert_eq!(code(&j), 1);
    assert!(
        out(&j).contains("\"ok\":false") && out(&j).contains("\"code\":\"N011\"") && out(&j).contains("\"input\":0"),
        "{}",
        out(&j)
    );
}

#[test]
fn a_program_the_file_lacks_is_refused_with_the_names_it_has() {
    let d = dir("no-program");
    let l = put(&d.join("log.json"), &log("nope", 0, "[]"));
    let o = wb(&["bench", "play", &playground(), &l]);
    assert_eq!(code(&o), 1, "{}", all(&o));
    assert!(err(&o).contains("N009") && err(&o).contains("lisp"), "{}", err(&o));
}

#[test]
fn a_log_that_is_not_a_run_log_exits_4_and_says_the_format() {
    let d = dir("badlog");
    let cases = [
        ("{ not json", "JSON"),
        (r#"{"program": "lisp", "seed": 0, "inputs": []}"#, "wb-run-log"),
        (
            r#"{"format": "wb-run-log", "program": "lisp", "seed": 0, "inputs": [{"T": 1.5, "kind": "event", "name": "pick", "value": null}]}"#,
            "inputs[0].T",
        ),
    ];
    for (i, (text, needle)) in cases.iter().enumerate() {
        let l = put(&d.join(format!("log{i}.json")), text);
        let o = wb(&["bench", "play", &playground(), &l]);
        assert_eq!(code(&o), 4, "{text}: {}", all(&o));
        let m = err(&o);
        assert!(m.contains(needle) && m.contains("wb bench play --help"), "{text}: {m}");
    }
    let o = wb(&["bench", "play", &playground(), "/nonexistent/log.json"]);
    assert_eq!(code(&o), 4);
    assert!(err(&o).contains("/nonexistent/log.json"), "{}", err(&o));
    let o = wb(&["bench", "play", "/nonexistent/x.bench", "--program", "p"]);
    assert_eq!(code(&o), 4);
}

#[test]
fn a_file_that_does_not_check_prints_check_rows_and_exits_1() {
    let d = dir("nocheck");
    let f = put(&d.join("main.bench"), "bench 1\nfn f() -> int { return nope }\n");
    let o = wb(&["bench", "play", &f, "--program", "p"]);
    assert_eq!(code(&o), 1, "{}", all(&o));
    assert!(
        out(&o).contains("main.bench:") && err(&o).contains("wb bench check"),
        "{}",
        all(&o)
    );
}

#[test]
fn a_trap_in_a_step_stops_the_run_prints_what_ran_and_still_writes_the_record() {
    let d = dir("trap");
    let src = r#"bench 1
pub builder B { n: int = 0 }
record S { xs: [int] = [int]() }
pub language B {
  fn clock(p: B) -> Clock { return .tick(seconds: 1.0) }
  fn init(p: B) -> S { return S() }
  fn step(st: inout S, p: B) {
    st.xs.push(1)
    if st.xs.count == 3 { st.xs.push(st.xs[7]) }
  }
}
pub let b = B()
"#;
    let f = put(&d.join("main.bench"), src);
    let rec = d.join("run.json").to_string_lossy().into_owned();
    let o = wb(&["bench", "play", &f, "--program", "b", "--until", "5", "--record", &rec]);
    assert_eq!(code(&o), 1, "{}", all(&o));
    assert!(
        out(&o).contains("@ 0/1") && out(&o).contains("@ 1/1") && !out(&o).contains("@ 2/1"),
        "{}",
        out(&o)
    );
    assert!(err(&o).contains("N015") && err(&o).contains("2/1"), "{}", err(&o));
    // q93trap: the trap row names the source line, not only the hook and the instant
    let want = format!("main.bench:{}", place_of(src, "st.xs[7]"));
    assert!(
        err(&o).contains(&want),
        "the trap row names no source line: {}",
        err(&o)
    );
    let r = wb(&["bench", "play", &f, "--replay", &rec]);
    assert_eq!(code(&r), 0, "a stop replays: {}", all(&r));
}

#[test]
fn a_package_the_program_uses_is_found_as_build_finds_it() {
    let d = dir("package");
    let pkg = "bench 1\nexport fn start() -> int { return 40 }\n";
    put(&d.join("packages/base/base.bench"), pkg);
    put(
        &d.join("packages/base/wb-package.json"),
        &format!(
            "{{\"name\": \"base\", \"version\": \"1.0.0\", \"modules\": [\"base.bench\"], \"files\": {{\"base.bench\": \"{}\"}}}}",
            hash_bytes(pkg.as_bytes())
        ),
    );
    let main = TICKER
        .replace("bench 1\n", "bench 1\nuse base\n")
        .replace("Counter().start(5)", "Counter().start(base.start())");
    let f = put(&d.join("app/main.bench"), &main);
    let o = wb(&["bench", "play", &f, "--program", "counter", "--until", "0"]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    assert!(out(&o).contains("total 40 after 1 steps"), "{}", out(&o));
}

#[test]
fn usage_errors_teach_and_help_has_an_example() {
    let h = wb(&["bench", "play", "--help"]);
    assert_eq!(code(&h), 0);
    let s = out(&h);
    for needle in [
        "wb-run-log",
        "\"T\"",
        "--replay",
        "--record",
        "--until",
        "--json",
        "--program",
        "example",
        "Exit",
    ] {
        assert!(s.contains(needle), "help lacks {needle}: {s}");
    }
    assert!(out(&wb(&["bench"])).contains("wb bench play"));
    let o = wb(&["bench", "play"]);
    assert_eq!(code(&o), 2);
    assert!(
        err(&o).contains("usage: wb bench play") && err(&o).contains("--help"),
        "{}",
        err(&o)
    );
    let o = wb(&["bench", "play", &playground(), "--bogus"]);
    assert_eq!(code(&o), 2);
    assert!(err(&o).contains("--bogus"), "{}", err(&o));
    let o = wb(&["bench", "play", &playground(), "--until", "soon", "--program", "lisp"]);
    assert_eq!(code(&o), 2);
    assert!(err(&o).contains("--until") && err(&o).contains("soon"), "{}", err(&o));
    let o = wb(&["bench", "play", &playground(), "log.json", "--replay", "rec.json"]);
    assert_eq!(code(&o), 2, "{}", all(&o));
    let o = wb(&[
        "bench",
        "play",
        &playground(),
        "--replay",
        "rec.json",
        "--record",
        "x.json",
    ]);
    assert_eq!(code(&o), 2, "{}", all(&o));
    let o = wb(&["bench", "play", &playground(), "--replay"]);
    assert_eq!(code(&o), 2, "{}", all(&o));
    // `play` is a near miss for a typo.
    let o = wb(&["bench", "plya"]);
    assert_eq!(code(&o), 2);
    assert!(err(&o).contains("wb bench play"), "{}", err(&o));
}

#[test]
fn on_a_demand_clock_the_default_end_includes_the_steps_records_past_a_max_cause() {
    let d = dir("demand-overflow");
    let src = r#"bench 1
union Edit { add(n: int) }
pub builder Counter { start: int = 0 }
record State { out total: int, steps: int = 0 }
pub language Counter {
  fn init(p: Counter) -> State { return State(total: p.start) }
  fn step(st: inout State, p: Counter, edits: [Edit max 2]) {
    st.steps += 1
    for e in edits {
      match e {
        .add(n) => { st.total += n }
      }
    }
  }
  fn text(st: State, p: Counter) -> String { return "total {st.total} after {st.steps} steps" }
}
pub let counter = Counter()
"#;
    let f = put(&d.join("main.bench"), src);
    let rec = |n: u32| format!("{{\"T\": \"1/1\", \"kind\": \"event\", \"name\": \"add\", \"value\": {{\"n\": {n}}}}}");
    let l = put(
        &d.join("log.json"),
        &log("counter", 0, &format!("[{}, {}, {}]", rec(1), rec(10), rec(100))),
    );
    let o = wb(&["bench", "play", &f, &l]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    let s = out(&o);
    assert!(s.contains("@ 1/1") && s.contains("total 11 after 1 steps"), "{s}");
    assert!(
        s.contains("@ 1001/1000") && s.contains("total 111 after 2 steps"),
        "{s}"
    );
    assert!(s.contains("ran to 1001/1000: 2 steps"), "{s}");
}

#[test]
fn engine_ir_plays_and_replays_a_log_with_the_same_hashes_as_the_tree() {
    let d = dir("engine");
    let l = put(&d.join("log.json"), &log("lisp", 3, PICK_JSON));
    let tree_rec = d.join("tree.json").to_string_lossy().into_owned();
    let ir_rec = d.join("ir.json").to_string_lossy().into_owned();
    let t = wb(&["bench", "play", &playground(), &l, "--record", &tree_rec]);
    let i = wb(&[
        "bench",
        "play",
        &playground(),
        &l,
        "--engine",
        "ir",
        "--record",
        &ir_rec,
    ]);
    assert_eq!((code(&t), code(&i)), (0, 0), "{}{}", all(&t), all(&i));
    assert!(out(&i).contains("engine ir"), "{}", out(&i));
    assert!(out(&t).contains("engine tree"), "{}", out(&t));
    assert_eq!(hashes(&out(&t)), hashes(&out(&i)));
    // A record made on one engine replays on the other.
    let r = wb(&["bench", "play", &playground(), "--replay", &tree_rec, "--engine", "ir"]);
    assert_eq!(code(&r), 0, "{}", all(&r));
    assert!(out(&r).contains("same state hashes"), "{}", out(&r));
    let j = wb(&["bench", "play", &playground(), &l, "--engine", "ir", "--json"]);
    assert!(
        out(&j).contains("\"engine\":{\"reason\":null,\"requested\":\"ir\",\"used\":\"ir\"}"),
        "{}",
        out(&j)
    );
    let bad = wb(&["bench", "play", &playground(), &l, "--engine", "fast"]);
    assert_eq!(code(&bad), 2, "{}", all(&bad));
    assert!(err(&bad).contains("tree") && err(&bad).contains("ir"), "{}", err(&bad));
}

#[test]
fn a_program_the_ir_does_not_lower_plays_on_the_tree_and_says_why() {
    let d = dir("engine-fallback");
    let src = r#"bench 1
pub builder Wide { }
type Unit = f64 in 0.0...1.0
record State { out x: Unit = 0.0 }
fn wide() -> f64 { return 0.5 }
pub language Wide {
  fn init(p: Wide) -> State { return State(x: Unit(wide())) }
  fn text(st: State, p: Wide) -> String { return "x {st.x}" }
}
pub let wide1 = Wide()
"#;
    let f = put(&d.join("main.bench"), src);
    let o = wb(&["bench", "play", &f, "--program", "wide1", "--engine", "ir"]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    assert!(out(&o).contains("engine tree"), "{}", out(&o));
    assert!(
        out(&o).contains("note: asked for ir, ran on tree: the IR interpreter cannot run it"),
        "{}",
        out(&o)
    );
}

#[test]
fn hash_every_writes_a_sparse_record_that_replays_and_names_the_interval_a_changed_hash_closes() {
    let d = dir("hash-every");
    let f = put(&d.join("main.bench"), TICKER);
    let rec = d.join("run.json").to_string_lossy().into_owned();
    // 0.5 s ticks to 4 s: nine steps; a checkpoint after the step at 0 and each second
    let o = wb(&[
        "bench",
        "play",
        &f,
        "--program",
        "counter",
        "--until",
        "4",
        "--hash-every",
        "checkpoints",
        "--record",
        &rec,
    ]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    let s = out(&o);
    assert!(s.contains("hash -"), "a step that kept no hash says so: {s}");
    let text = std::fs::read_to_string(&rec).unwrap();
    assert!(text.contains("\"hashEvery\":\"checkpoints\""), "{text}");
    let r = wb(&["bench", "play", &f, "--replay", &rec]);
    assert_eq!(code(&r), 0, "{}", all(&r));
    assert!(
        out(&r).contains("9 steps") && out(&r).contains("checkpoints"),
        "{}",
        out(&r)
    );
    // change the last kept hash (the end's): the interval is the steps since the checkpoint before it
    let kept = hashes(&text);
    let end = &kept[kept.len() - 2]; // init is last in canonical order, the end's the one before
    let bad = put(&d.join("bad.json"), &text.replacen(end, &"0".repeat(64), 1));
    let r = wb(&["bench", "play", &f, "--replay", &bad, "--bisect"]);
    assert_eq!(code(&r), 1, "{}", all(&r));
    let m = all(&r);
    assert!(m.contains("N005") && m.contains("first differing interval"), "{m}");
    assert!(m.contains("bisect:"), "{m}");
    // the two engines (tree and the reference) agree on every step of the interval
    assert!(m.contains("agree at every step"), "{m}");
    let j = wb(&["bench", "play", &f, "--replay", &bad, "--bisect", "--json"]);
    assert!(out(&j).contains("\"bisect\":"), "{}", out(&j));
}

#[test]
fn hash_every_and_bisect_are_refused_where_they_do_not_apply() {
    let d = dir("hash-every-refused");
    let f = put(&d.join("main.bench"), TICKER);
    let r = wb(&["bench", "play", &f, "--program", "counter", "--hash-every", "sometimes"]);
    assert_eq!(code(&r), 2, "{}", all(&r));
    assert!(err(&r).contains("--hash-every sometimes"), "{}", err(&r));
    let r = wb(&["bench", "play", &f, "--program", "counter", "--bisect"]);
    assert_eq!(code(&r), 2, "{}", all(&r));
    assert!(err(&r).contains("--replay"), "{}", err(&r));
}
