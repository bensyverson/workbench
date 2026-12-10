//! `wb run --store <file>` (bench/HOST.md `[host.persist]`): the `persist` values read at the start and written when the
//! live end keeps one. A habit tracker run twice, the second time a day later, finds what the first run kept.

use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

const WB: &str = env!("CARGO_BIN_EXE_wb");

const HABITS: &str = "bench 1
use host { WallTime, localDay }
use view { Node, View, el, text, send }

record Done { index: int in 0...9 }
record State { persist days: [i64 max 32] = [], persist streak: int = 0, today: i64 = 0 }
pub builder Habits { x: int = 0 }
pub language Habits {
  fn init(p: Habits) -> State { return State() }
  fn step(st: inout State, p: Habits, done: [Done max 1], w: WallTime) {
    st.today = localDay(w)
    for d in done {
      if !st.days.contains(st.today) {
        st.days.push(st.today)
        st.streak += 1
      }
    }
  }
  fn text(st: State, p: Habits) -> String {
    return \"today {st.today} streak {st.streak}\"
  }
}
pub let habits = Habits()

pub ui Habits {
  /// Done
  control done = .record
  /// Board
  fn board(st: State, p: Habits, v: View) -> Node {
    return el(.div, .(), [el(.button, .(key: \"done\", on: send(done, Done(index: 0))), [text(\"Done\")])])
  }
}
";

struct Dir(PathBuf);

impl Dir {
    fn new(name: &str) -> Dir {
        let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("wb-run-store-{name}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");
        std::fs::write(dir.join("habits.bench"), HABITS).expect("write");
        Dir(dir)
    }

    fn path(&self, name: &str) -> String {
        self.0.join(name).to_string_lossy().into_owned()
    }

    fn run(&self, args: &[&str], script: &str) -> Output {
        let file = self.path("habits.bench");
        let mut child = Command::new(WB)
            .arg("run")
            .arg(&file)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn wb");
        child
            .stdin
            .take()
            .expect("stdin")
            .write_all(script.as_bytes())
            .expect("write script");
        child.wait_with_output().expect("wait")
    }
}

fn out(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}
fn err(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}
fn ok(o: &Output) {
    assert_eq!(o.status.code(), Some(0), "{}{}", out(o), err(o));
}

const MARK: &str = "press label=Done\n";

#[test]
fn a_second_run_a_day_later_finds_what_the_first_kept() {
    let d = Dir::new("reopen");
    let store = d.path("store.json");
    let first = d.run(
        &["--store", &store, "--now", "2026-03-01T09:00:00Z"],
        &format!("{MARK}expect store=streak value=1\n"),
    );
    ok(&first);
    assert!(out(&first).contains("store streak = 1"), "{}", out(&first));
    let kept = std::fs::read_to_string(&store).expect("written");
    assert!(kept.contains("\"streak\":1"), "{kept}");
    assert!(!kept.contains("today"), "only persist fields: {kept}");

    let second = d.run(
        &["--store", &store, "--now", "2026-03-02T09:00:00Z"],
        &format!("expect store=streak value=1\nexpect state=streak value=1\n{MARK}expect store=streak value=2\n"),
    );
    ok(&second);
    let kept = std::fs::read_to_string(&store).expect("written");
    assert!(kept.contains("\"streak\":2"), "{kept}");
}

#[test]
fn the_same_day_again_changes_nothing_and_writes_nothing() {
    let d = Dir::new("same-day");
    let store = d.path("store.json");
    let now = ["--store", &store, "--now", "2026-03-01T09:00:00Z"];
    ok(&d.run(&now, MARK));
    let before = std::fs::read_to_string(&store).expect("written");
    let again = d.run(&now, MARK);
    ok(&again);
    assert!(!out(&again).contains("store streak"), "{}", out(&again));
    assert_eq!(std::fs::read_to_string(&store).unwrap(), before);
}

#[test]
fn without_a_store_nothing_is_kept() {
    let d = Dir::new("none");
    let o = d.run(
        &[],
        &format!("{MARK}expect state=streak value=1\nexpect store=streak value=1\n"),
    );
    assert_eq!(o.status.code(), Some(1), "{}{}", out(&o), err(&o));
    assert!(out(&o).contains("--store"), "{}", out(&o));
    assert!(!out(&o).contains("store streak ="), "{}", out(&o));
    assert_eq!(std::fs::read_dir(&d.0).unwrap().count(), 1, "no file was made");
}

#[test]
fn a_denied_store_reads_and_writes_nothing() {
    let d = Dir::new("denied");
    let store = d.path("store.json");
    std::fs::write(&store, "{\"streak\": 5}").unwrap();
    let o = d.run(
        &["--store", &store, "--deny", "host.store"],
        &format!("expect state=streak value=0\n{MARK}"),
    );
    ok(&o);
    assert_eq!(std::fs::read_to_string(&store).unwrap(), "{\"streak\": 5}");
}

#[test]
fn a_store_file_that_does_not_read_is_refused_and_left_alone() {
    for bad in ["not json", "[1, 2]", "3"] {
        let d = Dir::new("bad");
        let store = d.path("store.json");
        std::fs::write(&store, bad).unwrap();
        let o = d.run(&["--store", &store], MARK);
        assert_eq!(o.status.code(), Some(4), "{bad}: {}{}", out(&o), err(&o));
        assert!(err(&o).contains("--store"), "{}", err(&o));
        assert_eq!(std::fs::read_to_string(&store).unwrap(), bad);
    }
}

#[test]
fn a_kept_value_of_another_shape_is_noted_and_fields_the_program_lacks_are_left_in_the_file() {
    let d = Dir::new("shape");
    let store = d.path("store.json");
    std::fs::write(&store, "{\"streak\": \"many\", \"old\": true}").unwrap();
    let o = d.run(&["--store", &store], &format!("diagnostics\n{MARK}"));
    ok(&o);
    assert!(out(&o).contains("N027"), "the dropped value is said: {}", out(&o));
    let kept = std::fs::read_to_string(&store).unwrap();
    assert!(kept.contains("\"old\":true") && kept.contains("\"streak\":1"), "{kept}");
}
