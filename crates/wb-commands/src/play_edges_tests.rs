//! `wb bench play`'s low edges (leaf Tzsnle): a run with no end in sight, inputs the run stops before, and a value the
//! snapshot cannot show.

use crate::{Exit, Host, Output, run_cli};
use bench_check::SourceProvider;

/// One entry file and the files it reads (a log), in memory.
struct Mem {
    entry: String,
    files: Vec<(&'static str, String)>,
}

impl SourceProvider for Mem {
    fn file(&self, _: &str) -> Option<String> {
        None
    }
    fn package(&self, _: &str) -> Option<String> {
        None
    }
}

impl Host for Mem {
    fn read_entry(&self, _: &str) -> Result<String, String> {
        Ok(self.entry.clone())
    }
    fn read_bytes(&self, path: &str) -> Result<Vec<u8>, String> {
        let f = self.files.iter().find(|(p, _)| *p == path);
        f.map(|(_, t)| t.clone().into_bytes())
            .ok_or_else(|| "no such file".to_string())
    }
    fn write_file(&self, _: &str, _: &[u8]) -> Result<(), String> {
        Ok(())
    }
}

/// Runs on one big stack as `wb` does, so a long run is not a thread per interpreter call.
fn play(entry: &str, files: Vec<(&'static str, String)>, args: &[&str]) -> Output {
    let entry = entry.to_string();
    let mut all = vec!["bench".to_string(), "play".to_string(), "t.bench".to_string()];
    all.extend(args.iter().map(|a| (*a).to_string()));
    bench_eval::run_on_stack(bench_eval::NATIVE_STACK_CAP + (64 << 20), move || {
        run_cli(&all, &Mem { entry, files })
    })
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

/// A run to the cap is about three seconds of a debug build's work, so the text form is a prerelease test and the fast
/// suite runs the JSON form once.
#[test]
#[ignore = "prerelease"]
fn an_until_that_would_play_past_the_cap_stops_there_and_says_so_in_text() {
    let o = play(TICK, Vec::new(), &["--program", "b", "--until", "100000"]);
    assert_eq!(o.exit, Exit::Conflict, "{} {}", o.stdout.len(), o.stderr);
    assert!(o.stderr.contains("stopped after 100000 steps"), "{}", o.stderr);
}

#[test]
fn an_until_that_would_play_past_the_cap_stops_there_and_says_so() {
    let o = play(
        TICK,
        Vec::new(),
        &["--program", "b", "--until", "100000", "--json", "--last"],
    );
    assert_eq!(o.exit, Exit::Conflict, "{} {}", o.stdout.len(), o.stderr);
    assert!(
        o.stdout.contains("\"capped\":true") && o.stdout.contains("\"ok\":false"),
        "{}",
        o.stdout.len()
    );
    // and a long run under the cap still plays
    let o = play(TICK, Vec::new(), &["--program", "b", "--until", "20", "--last"]);
    assert_eq!(o.exit, Exit::Ok, "{}", o.stderr);
    assert!(
        o.stdout.contains("... 40 earlier steps not shown (--last)"),
        "{}",
        o.stdout
    );
}

#[test]
fn inputs_stamped_after_until_are_reported_not_silently_left() {
    let log = r#"{"format":"wb-run-log","program":"b","seed":0,"inputs":[{"T":"3/1","kind":"event","name":"notes","value":{"pitch":1}}]}"#;
    let files = vec![("log.json", log.to_string())];
    let o = play(TICK, files.clone(), &["log.json", "--until", "2"]);
    assert_eq!(o.exit, Exit::Ok, "{} {}", o.stdout, o.stderr);
    assert!(o.stdout.contains("1 input stamped after --until"), "{}", o.stdout);
    let o = play(TICK, files.clone(), &["log.json", "--until", "2", "--json"]);
    assert!(o.stdout.contains("\"unapplied\":1"), "{}", o.stdout);
    // none past it: nothing said
    let o = play(TICK, files, &["log.json", "--until", "4"]);
    assert!(!o.stdout.contains("after --until"), "{}", o.stdout);
}

/// A value output nested deeper than JSON holds: its row and its JSON say so, not nothing.
const DEEP: &str = r#"bench 1
record Node { next: [Node] }
pub builder B { x: int = 0 }
record State { out tree: Node, out n: int }
fn nest() -> Node {
  var t = Node(next: [Node]())
  for i in 0..<300 {
    t = Node(next: [t])
  }
  return t
}
pub language B {
  fn clock(p: B) -> Clock { return .demand }
  fn init(p: B) -> State { return State(tree: nest(), n: 4) }
}
pub let b = B()
"#;

#[test]
fn an_output_that_has_no_json_form_is_named_not_dropped() {
    let o = play(DEEP, Vec::new(), &["--program", "b"]);
    assert_eq!(o.exit, Exit::Ok, "{} {}", o.stdout, o.stderr);
    assert!(o.stdout.contains("out n = 4"), "{}", o.stdout);
    assert!(o.stdout.contains("out tree is not shown"), "{}", o.stdout);
    let o = play(DEEP, Vec::new(), &["--program", "b", "--json"]);
    assert!(o.stdout.contains("\"unshown\":[\"out tree"), "{}", o.stdout);
}
