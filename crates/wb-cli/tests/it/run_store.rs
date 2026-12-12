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

    /// `run` with a wall-time bound: `None` when `wb run` did not answer within the bound (a hang on
    /// a planted file, which is what these probes plant). The bound fails the test instead of
    /// hanging the suite, as the C platform's probes do (rev_cli_probes.rs's `drive_bounded`).
    fn run_bounded(&self, args: &[&str], script: &str, bound: std::time::Duration) -> Option<Output> {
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
        let start = std::time::Instant::now();
        loop {
            match child.try_wait().expect("wb is waited on") {
                Some(_) => return Some(child.wait_with_output().expect("the output reads")),
                None => {
                    if start.elapsed() > bound {
                        let _ = child.kill();
                        let _ = child.wait();
                        return None;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(50));
                }
            }
        }
    }
}

/// Makes a FIFO at `path` (the test's hostile file), as the C platform's probes do.
fn mkfifo(path: &str) {
    let st = Command::new("mkfifo")
        .arg(path)
        .status()
        .unwrap_or_else(|e| panic!("mkfifo runs: {e}"));
    assert!(st.success(), "mkfifo {path} succeeds");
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

/// A symlink somebody planted at the store's temp name `<store>.part`: the write opened it with
/// O_CREAT|O_TRUNC and no O_EXCL (`std::fs::write`), so the store's text was written through to the
/// link's target — the person's file, truncated and replaced — and the rename then moved the link
/// itself over the store. The temp is now made with O_EXCL (`create_new`), so a planted link is
/// refused and never followed, and the store stays intact (the C platform's answer, platform_cli.c's
/// `cli_store_write`; the probe beside it: rev_cli_probes.rs's
/// `a_planted_symlink_at_the_part_name_is_not_written_through`).
#[test]
fn a_planted_symlink_at_the_store_temp_is_not_written_through() {
    let d = Dir::new("part-link");
    let store = d.path("store.json");
    let victim = d.path("victim.txt");
    std::fs::write(&victim, b"precious").unwrap();
    std::os::unix::fs::symlink(&victim, d.path("store.json.part")).unwrap();
    let o = d.run(
        &["--store", &store, "--now", "2026-03-01T09:00:00Z"],
        &format!("{MARK}expect store=streak value=1\n"),
    );
    assert_eq!(o.status.code(), Some(4), "the write is refused: {}{}", out(&o), err(&o));
    assert!(
        err(&o).contains("store.json.part"),
        "the refusal names the temp: {}",
        err(&o)
    );
    assert_eq!(
        std::fs::read(&victim).unwrap(),
        b"precious",
        "the person's file is not written through"
    );
    assert!(
        !std::path::Path::new(&store).exists(),
        "the store stays intact: it was never made"
    );
    let meta = std::fs::symlink_metadata(d.path("store.json.part")).unwrap();
    assert!(meta.file_type().is_symlink(), "the planted link is left as it is");
}

/// A FIFO somebody planted at the store's temp name: `open(O_WRONLY)` on it blocks until a reader
/// appears, so the store write hung and the run never answered. The temp is now made with O_EXCL,
/// which answers EEXIST for the FIFO at once, and the FIFO is refused instead of written (the C
/// platform's answer; the probe beside it: rev_cli_probes.rs's
/// `a_planted_fifo_at_the_part_name_does_not_hang_the_write`). Bounded: a hang fails the test.
#[test]
fn a_planted_fifo_at_the_store_temp_answers_instead_of_hanging() {
    let d = Dir::new("part-fifo");
    let store = d.path("store.json");
    mkfifo(&d.path("store.json.part"));
    let got = d.run_bounded(
        &["--store", &store, "--now", "2026-03-01T09:00:00Z"],
        &format!("{MARK}expect store=streak value=1\n"),
        std::time::Duration::from_secs(30),
    );
    let o = got.expect("the run answers within the bound instead of hanging on the FIFO");
    assert_eq!(o.status.code(), Some(4), "{}{}", out(&o), err(&o));
    assert!(
        err(&o).contains("store.json.part"),
        "the refusal names the temp: {}",
        err(&o)
    );
    assert!(!std::path::Path::new(&store).exists(), "the store was never written");
    let meta = std::fs::symlink_metadata(d.path("store.json.part")).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        assert_eq!(meta.mode() & 0o170000, 0o010000, "the planted FIFO is left as it is");
    }
}

/// The forms that work today, kept: a regular temp of an earlier crash (the rename never ran) is
/// replaced — unlinked and remade — and the store is written into place, as `std::fs::write` over an
/// existing file did before.
#[test]
fn a_stale_regular_temp_is_replaced() {
    let d = Dir::new("part-stale");
    let store = d.path("store.json");
    std::fs::write(d.path("store.json.part"), b"stale junk from a crash").unwrap();
    let o = d.run(
        &["--store", &store, "--now", "2026-03-01T09:00:00Z"],
        &format!("{MARK}expect store=streak value=1\n"),
    );
    ok(&o);
    let kept = std::fs::read_to_string(&store).expect("written");
    assert!(kept.contains("\"streak\":1"), "{kept}");
    assert!(
        !std::path::Path::new(&d.path("store.json.part")).exists(),
        "the temp is renamed into place, not left behind"
    );
}

/// The forms that work today, kept: a store path in a folder that does not exist reads as an empty
/// store (the run goes), and the write is refused with the remedy, as `std::fs::write`'s ENOENT did
/// before (the temp cannot be made in a folder that is not there).
#[test]
fn a_store_in_a_folder_that_does_not_exist_reads_and_its_write_is_refused() {
    let d = Dir::new("missing-folder");
    let store = d.path("no/such/folder/store.json");
    let o = d.run(
        &["--store", &store, "--now", "2026-03-01T09:00:00Z"],
        &format!("{MARK}expect store=streak value=1\n"),
    );
    assert_eq!(o.status.code(), Some(4), "{}{}", out(&o), err(&o));
    assert!(
        err(&o).contains("Name a file in a folder that exists"),
        "the remedy is said: {}",
        err(&o)
    );
    assert!(out(&o).contains("store streak = 1"), "the run itself went: {}", out(&o));
}
