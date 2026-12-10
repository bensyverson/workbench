//! `Save` headless (bench/HOST.md `[host.headless]`, `[host.save]`): `done` with the file written by the host's writer,
//! `respond` and a denied capability give each other outcome, `expect effect=` reads what was asked and `expect saved=`
//! what was saved.

use super::headless_page::program;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;
use wb_base::{Value, base64, canonical, sha256};
use wb_core::headless::{Page, Row, Status, batch_text};
use wb_core::texts::{Doc, Open, PackageDoc};
use wb_host::{Capability, Settings};

const REPORT: &str = r#"bench 1
use host { Save, Saved }
use view { Node, View, el, text }

record Go { file: String = "report.csv" }
record State { said: [String max 9] = [] }
pub builder Report { x: int = 0 }
pub language Report {
  fn init(p: Report) -> State { return State() }
  fn step(st: inout State, p: Report, go: [Go max 4], asks: inout [Save max 4], answers: [Saved max 4]) {
    for g in go { asks.push(Save(name: g.file, media: "text/csv", bytes: "a,b".utf8)) }
    for a in answers {
      let line = match a {
        .done(request) => "done " + request.name
        .refused(request, why) => "refused {why}"
        .failed(request, why) => "failed " + why
      }
      st.said.push(line)
    }
  }
  fn text(st: State, p: Report) -> String { return "{st.said.count}" }
}
pub let report = Report()

pub ui Report {
  /// Export
  control go = .record
  /// Board
  fn board(st: State, p: Report, v: View) -> Node { return el(.div, .(), [text("{st.said.count}")]) }
}
"#;

type Written = Rc<RefCell<BTreeMap<String, Vec<u8>>>>;

fn report() -> (Page, Written) {
    let written: Written = Rc::default();
    let out = written.clone();
    let page = Page::open(program(REPORT)).with_writer(move |name, bytes| {
        out.borrow_mut().insert(name.to_owned(), bytes.to_vec());
        Ok(())
    });
    (page, written)
}

#[track_caller]
fn passes(page: &mut Page, script: &str) -> String {
    let b = page.run_script(script);
    let text = batch_text(&b);
    assert!(!b.failed(), "{text}");
    text
}

#[test]
fn a_save_is_listed_done_written_and_heard_on_a_later_instant() {
    let (mut page, written) = report();
    let text = passes(
        &mut page,
        "control name=go file=report.csv\n\
         expect effect=asks value=1\n\
         expect effect=asks value=0\n\
         expect saved=report.csv value=3\n\
         expect saved=report.csv has=a,b\n\
         expect state=said[0] value=\"done report.csv\"\n",
    );
    assert!(
        text.contains("effect asks Save(name: \"report.csv\", media: \"text/csv\", bytes: 3 bytes)"),
        "{text}"
    );
    assert!(
        text.contains("input answers .done(request: Save(name: \"report.csv\""),
        "{text}"
    );
    assert_eq!(written.borrow().get("report.csv").map(Vec::as_slice), Some(&b"a,b"[..]));
}

#[test]
fn the_effect_rows_are_one_a_line_and_has_reads_them() {
    let (mut page, _) = report();
    passes(
        &mut page,
        "control name=go file=a.csv\ncontrol name=go file=b.csv\nexpect effect=asks has=b.csv\n",
    );
}

#[test]
fn respond_answers_the_next_requests_in_turn_and_a_refused_file_is_not_saved() {
    let (mut page, written) = report();
    passes(
        &mut page,
        "respond to=asks outcome=refused why=declined\n\
         respond to=asks outcome=failed why=\"disk full\"\n\
         respond to=asks outcome=refused why=tooLarge\n\
         control name=go file=report.csv\n\
         control name=go file=report.csv\n\
         control name=go file=report.csv\n\
         expect state=said[0] value=\"refused declined\"\n\
         expect state=said[1] value=\"failed disk full\"\n\
         expect state=said[2] value=\"refused tooLarge\"\n",
    );
    assert!(written.borrow().is_empty());
    let b = page.run_script("expect saved=report.csv value=3\n");
    assert!(b.failed(), "nothing was saved: {}", batch_text(&b));
    // the queue is spent: the next one is the default
    passes(
        &mut page,
        "control name=go file=report.csv\nexpect saved=report.csv value=3\n",
    );
}

#[test]
fn a_denied_place_answers_not_offered_whatever_is_queued() {
    let mut settings = Settings::default();
    settings.deny(Capability::FileSave.id()).unwrap();
    let mut page = Page::open_with(program(REPORT), &settings);
    let text = passes(
        &mut page,
        "respond to=asks outcome=done\ncontrol name=go file=report.csv\nexpect state=said[0] value=\"refused notOffered\"\n\
         expect effect=asks value=1\n",
    );
    assert!(text.contains(".refused(request: Save("), "{text}");
}

#[test]
fn a_writer_that_cannot_write_and_a_name_that_is_no_name_are_failed() {
    let mut page = Page::open(program(REPORT)).with_writer(|_, _| Err("the disk is full".to_owned()));
    passes(
        &mut page,
        "control name=go file=report.csv\nexpect state=said[0] value=\"failed the disk is full\"\n\
         control name=go file=a/b.csv\nexpect state=said[1] has=\"failed the file name\"\n\
         expect effect=asks value=2\n",
    );
}

#[test]
fn respond_to_a_port_that_takes_no_requests_is_refused() {
    let (mut page, _) = report();
    let b = page.run_script("respond to=answers outcome=done\n");
    match &b.blocks[0].status {
        Status::Error { message, tip, .. } => {
            assert!(message.contains("answers"), "{message}");
            assert!(tip.contains("asks"), "the tip names the ports there are: {tip}");
        }
        s => panic!("{s:?}"),
    }
}

#[test]
fn a_program_that_saves_on_every_answer_is_stopped_and_said() {
    let text = REPORT.replace(
        "st.said.push(line)",
        "asks.push(Save(name: \"again.csv\", media: \"\", bytes: line.utf8))",
    );
    let mut page = Page::open(program(&text));
    let b = page.run_script("control name=go file=report.csv\n");
    let rows = &b.blocks[0].rows;
    assert!(
        rows.iter().any(|r| matches!(r, Row::Note(n) if n.contains("saves"))),
        "{}",
        batch_text(&b)
    );
    assert!(rows.len() < 500, "{}", rows.len());
}

const SAVER: &str = "bench 1
use host { Save, Saved }

record State { said: int = 0 }
export builder Day { step: int in 1...5 = 1 }
pub language Day {
  fn clock(p: Day) -> Clock { return .tick(seconds: 0.1) }
  fn init(p: Day) -> State { return State() }
  fn step(st: inout State, p: Day, asks: inout [Save max 2], answers: [Saved max 2], t: Time) {
    if t.now > 0.15 && t.now < 0.25 { asks.push(Save(name: \"part.txt\", media: \"text/plain\", bytes: \"x\".utf8)) }
    for a in answers { match a {
      .done(request) => { st.said = 1 }
      .refused(request, why) => { st.said = 2 }
      .failed(request, why) => { st.said = 3 }
    } }
  }
  fn text(st: State, p: Day) -> String { return \"{st.said}\" }
}
";

#[test]
fn a_workbench_answers_by_the_parts_port() {
    let files = Value::object([(
        "day.bench",
        Value::string(format!("sha256-{}", base64::encode(&sha256(SAVER.as_bytes())))),
    )]);
    let manifest = Value::object([
        ("name", Value::string("days")),
        ("version", Value::string("1.0.0")),
        ("modules", Value::Array(vec![Value::string("day.bench")])),
        ("files", files),
    ]);
    let open = Open {
        book: Vec::new(),
        program: Some((
            "w.bench".into(),
            "bench 1\nuse workbench { Workbench }\nuse days { Day }\nlet a = Day()\nlet c = Day()\n\
             pub let w = Workbench()\n  .part(a)\n  .part(c)\n  .show(a)\n"
                .into(),
        )),
        packages: vec![PackageDoc {
            label: "days".into(),
            files: vec![
                Doc {
                    path: "day.bench".into(),
                    bytes: SAVER.into(),
                },
                Doc {
                    path: "wb-package.json".into(),
                    bytes: canonical(&manifest).into_bytes(),
                },
            ],
        }],
    };
    let mut page = Page::open(open);
    passes(
        &mut page,
        "respond to=c.asks outcome=refused why=declined\nwait for=1\n\
         expect state=a.said value=1\nexpect state=c.said value=2\n\
         expect effect=a.asks value=1\nexpect effect=c.asks value=1\nexpect saved=part.txt value=1\n",
    );
}
