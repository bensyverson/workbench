//! `wb run --out <dir>` (bench/HOST.md `[host.headless]`): where `Save` writes its files; without it a save is listed,
//! answered `done` and written nowhere.

use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

const WB: &str = env!("CARGO_BIN_EXE_wb");

const EXPORT: &str = "bench 1
use host { Save, Saved }
use view { Node, View, el, text }

record Go { file: String = \"report.csv\" }
record State { said: String = \"\" }
pub builder Report { x: int = 0 }
pub language Report {
  fn init(p: Report) -> State { return State() }
  fn step(st: inout State, p: Report, go: [Go max 4], asks: inout [Save max 4], answers: [Saved max 4]) {
    for g in go { asks.push(Save(name: g.file, media: \"text/csv\", bytes: \"a,b\".utf8)) }
    for a in answers {
      st.said = match a {
        .done(request) => \"done \" + request.name
        .refused(request, why) => \"refused {why}\"
        .failed(request, why) => \"failed \" + why
      }
    }
  }
  fn text(st: State, p: Report) -> String { return st.said }
}
pub let report = Report()

pub ui Report {
  /// Export
  control go = .record
  /// Board
  fn board(st: State, p: Report, v: View) -> Node { return el(.div, .(), [text(st.said)]) }
}
";

struct Dir(PathBuf);

impl Dir {
    fn new(name: &str) -> Dir {
        let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("wb-run-save-{name}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");
        std::fs::write(dir.join("export.bench"), EXPORT).expect("write");
        Dir(dir)
    }

    fn path(&self, name: &str) -> String {
        self.0.join(name).to_string_lossy().into_owned()
    }

    fn run(&self, args: &[&str], script: &str) -> Output {
        let file = self.path("export.bench");
        let mut child = Command::new(WB)
            .arg("run")
            .arg(&file)
            .args(args)
            .current_dir(&self.0)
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
    format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    )
}

#[test]
fn out_writes_each_saved_file_into_the_folder_it_makes() {
    let dir = Dir::new("writes");
    let o = dir.run(
        &["--out", "files"],
        "control name=go file=report.csv\nexpect text=report value=\"done report.csv\"\n",
    );
    assert_eq!(o.status.code(), Some(0), "{}", out(&o));
    assert_eq!(std::fs::read(dir.0.join("files/report.csv")).expect("written"), b"a,b");
}

#[test]
fn without_out_a_save_is_listed_done_and_written_nowhere() {
    let dir = Dir::new("listed");
    let o = dir.run(
        &[],
        "control name=go file=report.csv\nexpect text=report value=\"done report.csv\"\n",
    );
    assert_eq!(o.status.code(), Some(0), "{}", out(&o));
    assert!(out(&o).contains("effect asks Save(name: \"report.csv\""), "{}", out(&o));
    assert!(!dir.0.join("report.csv").exists());
}

#[test]
fn a_file_that_cannot_be_written_is_the_programs_failed_outcome() {
    let dir = Dir::new("unwritable");
    std::fs::write(dir.0.join("files"), "in the way").expect("write");
    let o = dir.run(
        &["--out", "files"],
        "control name=go file=report.csv\nexpect text=report has=\"failed \"\n",
    );
    assert_eq!(o.status.code(), Some(0), "{}", out(&o));
}

#[test]
fn out_needs_a_folder() {
    let dir = Dir::new("flag");
    let o = dir.run(&["--out"], "");
    assert_eq!(o.status.code(), Some(2), "{}", out(&o));
    assert!(out(&o).contains("`--out` needs a folder"), "{}", out(&o));
}

const SAVE_ONE: &str = "control name=go file=report.csv\nexpect text=report value=\"done report.csv\"\n";

#[test]
fn a_persons_file_beside_the_saved_one_is_left_alone() {
    let dir = Dir::new("beside");
    std::fs::create_dir_all(dir.0.join("files")).expect("mkdir");
    std::fs::write(dir.0.join("files/report.csv.part"), "mine").expect("write");
    let o = dir.run(&["--out", "files"], SAVE_ONE);
    assert_eq!(o.status.code(), Some(0), "{}", out(&o));
    assert_eq!(
        std::fs::read(dir.0.join("files/report.csv.part")).expect("kept"),
        b"mine"
    );
    assert_eq!(std::fs::read(dir.0.join("files/report.csv")).expect("written"), b"a,b");
}

#[cfg(unix)]
#[test]
fn a_link_in_the_folder_is_not_written_through() {
    let dir = Dir::new("link");
    std::fs::create_dir_all(dir.0.join("files")).expect("mkdir");
    std::fs::write(dir.0.join("outside"), "keep").expect("write");
    std::os::unix::fs::symlink("../outside", dir.0.join("files/report.csv.part")).expect("link");
    let o = dir.run(&["--out", "files"], SAVE_ONE);
    assert_eq!(o.status.code(), Some(0), "{}", out(&o));
    assert_eq!(std::fs::read(dir.0.join("outside")).expect("kept"), b"keep");
    assert_eq!(std::fs::read(dir.0.join("files/report.csv")).expect("written"), b"a,b");
}
