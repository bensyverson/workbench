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

#[test]
fn a_second_save_of_one_name_in_one_run_is_numbered() {
    let dir = Dir::new("numbered");
    let o = dir.run(
        &["--out", "files"],
        "control name=go file=report.csv\ncontrol name=go file=report.csv\ncontrol name=go file=report.csv\n",
    );
    assert_eq!(o.status.code(), Some(0), "{}", out(&o));
    assert_eq!(std::fs::read(dir.0.join("files/report.csv")).expect("first"), b"a,b");
    assert_eq!(std::fs::read(dir.0.join("files/report-2.csv")).expect("second"), b"a,b");
    assert_eq!(std::fs::read(dir.0.join("files/report-3.csv")).expect("third"), b"a,b");
}

#[test]
fn a_numbered_save_is_named_where_it_landed() {
    let dir = Dir::new("named");
    let o = dir.run(
        &["--out", "files"],
        "control name=go file=report.csv\ncontrol name=go file=report.csv\n",
    );
    assert_eq!(o.status.code(), Some(0), "{}", out(&o));
    let text = out(&o);
    assert!(
        text.contains("report-2.csv"),
        "the output names the file the second save actually wrote: {text}"
    );
}

#[test]
fn an_unnumbered_save_adds_no_line() {
    let dir = Dir::new("unnumbered-line");
    let o = dir.run(&["--out", "files"], SAVE_ONE);
    assert_eq!(o.status.code(), Some(0), "{}", out(&o));
    assert!(
        !out(&o).contains("wrote"),
        "only a numbered save needs a line of its own: {}",
        out(&o)
    );
}

#[test]
fn a_file_from_before_the_run_is_replaced_by_the_first_save() {
    let dir = Dir::new("replaced");
    std::fs::create_dir_all(dir.0.join("files")).expect("mkdir");
    std::fs::write(dir.0.join("files/report.csv"), "mine").expect("write");
    let o = dir.run(&["--out", "files"], SAVE_ONE);
    assert_eq!(o.status.code(), Some(0), "{}", out(&o));
    assert_eq!(std::fs::read(dir.0.join("files/report.csv")).expect("written"), b"a,b");
}

#[test]
fn a_dotfile_name_is_numbered_before_its_extension() {
    let dir = Dir::new("dotfile");
    let o = dir.run(
        &["--out", "files"],
        "control name=go file=.hidden.txt\ncontrol name=go file=.hidden.txt\n",
    );
    assert_eq!(o.status.code(), Some(0), "{}", out(&o));
    assert!(dir.0.join("files/.hidden.txt").exists());
    assert!(dir.0.join("files/.hidden-2.txt").exists());
}

#[test]
fn a_name_already_ending_in_2_is_numbered_from_its_stem() {
    let dir = Dir::new("ends-in-2");
    std::fs::create_dir_all(dir.0.join("files")).expect("mkdir");
    std::fs::write(dir.0.join("files/report-2.csv"), "mine").expect("write");
    let o = dir.run(
        &["--out", "files"],
        "control name=go file=report-2.csv\ncontrol name=go file=report-2.csv\n",
    );
    assert_eq!(o.status.code(), Some(0), "{}", out(&o));
    // the first save replaces the file from before the run; the second is numbered from the stem
    assert_eq!(std::fs::read(dir.0.join("files/report-2.csv")).expect("first"), b"a,b");
    assert_eq!(
        std::fs::read(dir.0.join("files/report-2-2.csv")).expect("second"),
        b"a,b"
    );
}

#[test]
fn a_number_this_run_has_used_is_skipped() {
    let dir = Dir::new("skip");
    let o = dir.run(
        &["--out", "files"],
        "control name=go file=report-2.csv\ncontrol name=go file=report.csv\ncontrol name=go file=report.csv\n",
    );
    assert_eq!(o.status.code(), Some(0), "{}", out(&o));
    // the Program's own report-2.csv is not written over by the second report.csv
    assert!(dir.0.join("files/report-2.csv").exists());
    assert!(dir.0.join("files/report.csv").exists());
    assert!(dir.0.join("files/report-3.csv").exists());
}

/// A folder may fold case (macOS does by default), so two names that differ only in case are one file there.
#[test]
fn a_name_that_differs_only_in_case_is_numbered() {
    let dir = Dir::new("case");
    let o = dir.run(
        &["--out", "files"],
        "control name=go file=Report.csv\ncontrol name=go file=report.csv\n",
    );
    assert_eq!(o.status.code(), Some(0), "{}", out(&o));
    assert!(dir.0.join("files/Report.csv").exists());
    assert!(dir.0.join("files/report-2.csv").exists());
}

#[test]
fn a_name_with_no_extension_is_refused_and_nothing_is_written() {
    let dir = Dir::new("no-extension");
    let o = dir.run(
        &["--out", "files"],
        "control name=go file=report\nexpect text=report has=\"failed \"\n",
    );
    assert_eq!(o.status.code(), Some(0), "{}", out(&o));
    assert!(!dir.0.join("files/report").exists());
    assert!(!dir.0.join("files/report-2").exists());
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

#[test]
#[ignore = "rev95, to file (a decision): a numbered save writes over a file of that name from before the run"]
fn a_numbered_save_leaves_a_file_from_before_the_run() {
    let dir = Dir::new("numbered-over");
    std::fs::create_dir_all(dir.0.join("files")).expect("mkdir");
    std::fs::write(dir.0.join("files/report-2.csv"), "mine").expect("write");
    let o = dir.run(
        &["--out", "files"],
        "control name=go file=report.csv\ncontrol name=go file=report.csv\n",
    );
    assert_eq!(o.status.code(), Some(0), "{}", out(&o));
    assert_eq!(std::fs::read(dir.0.join("files/report-2.csv")).expect("kept"), b"mine");
}
