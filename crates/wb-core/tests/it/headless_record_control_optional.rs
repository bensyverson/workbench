//! `wb run`'s `control` on a `.record` Control takes each field's default when the command omits it,
//! an optional field's `none` included (leaf kGZixO): a field left out is left out of the record, and the run
//! reads it as a Program's own record construction reads it (`[rec.record]`: an optional field defaults to
//! `none`). A field with no default and no value still fails N012.

use super::headless_page::program;
use wb_core::headless::{Page, Status, batch_text};

const SRC: &str = r#"bench 1
use view { Node, View, el, text }

enum Act { reset, go }
enum Wave { sine, square }
record Col { r: f64, g: f64 }
record ActRec { what: Act, col: Col? = none, wave: Wave? = .square, bare: int? }
record Bare { x: int?, y: String? }
let SEVEN: int = 7
record CRec { n: int = SEVEN }
record St { n: int = 0, colnone: int = 0, wavenone: int = 0, barenone: int = 0, xnone: int = 0, ynone: int = 0, cn: int = 0 }
pub builder Actor { stepf: f64 in 0...1 = 0.5 }
pub language Actor {
  fn clock(p: Actor) -> Clock { return .tick(seconds: 0.1) }
  fn init(p: Actor) -> St { return St(n: 0, colnone: 0, wavenone: 0, barenone: 0, xnone: 0, ynone: 0, cn: 0) }
  fn step(st: inout St, p: Actor, act: [ActRec last 1], bare: [Bare last 1], comp: [CRec last 1]) {
    for a in act {
      st.n += 1
      if a.col == none {
        st.colnone += 1
      }
      if a.wave == none {
        st.wavenone += 1
      }
      if a.bare == none {
        st.barenone += 1
      }
    }
    for b in bare {
      st.n += 1
      if b.x == none {
        st.xnone += 1
      }
      if b.y == none {
        st.ynone += 1
      }
    }
    for c in comp {
      st.cn = c.n
    }
  }
  fn text(st: St, p: Actor) -> String { return "n {st.n}" }
}

pub let actor = Actor()

pub ui Actor {
  control act = .record
  control bare = .record
  control comp = .record
  fn board(st: St, p: Actor, v: View) -> Node {
    return el(.div, .(), [text("n {st.n}")])
  }
}
"#;

fn actor() -> Page {
    Page::open(program(SRC))
}

/// The reported case: `control name=act what=.reset` on a record with `col: Col? = none` was refused
/// N012 'field col is missing and has no default'. The optional fields the command omits take their
/// defaults: `col` and `bare` are `none`, `wave` takes its literal `.square`, `what` is given.
#[test]
fn a_control_takes_an_optional_fields_default_when_its_value_omits_it() {
    let mut page = actor();
    let b = page.run_script(
        "control name=act what=.reset\n\
         expect state=n value=1\n\
         expect state=colnone value=1\n\
         expect state=barenone value=1\n\
         expect state=wavenone value=0\n",
    );
    assert!(!b.failed(), "{}", batch_text(&b));
}

/// A record of only optional fields plays with a bare `control name=` line: every field is `none`.
#[test]
fn a_record_of_only_optional_fields_plays_with_a_bare_control_line() {
    let mut page = actor();
    let b = page.run_script(
        "control name=bare\n\
         expect state=n value=1\n\
         expect state=xnone value=1\n\
         expect state=ynone value=1\n",
    );
    assert!(!b.failed(), "{}", batch_text(&b));
}

/// A field whose default is not a literal (a constant) takes it when the command omits it, as the
/// run's own record reading does for any field it fills from a default.
#[test]
fn a_computed_default_is_taken_when_the_value_omits_it() {
    let mut page = actor();
    let b = page.run_script("control name=comp\nexpect state=cn value=7\n");
    assert!(!b.failed(), "{}", batch_text(&b));
}

/// A field with no default and no value still fails N012, and the run is unchanged: the fix fills
/// defaults, it does not drop the refusal.
#[test]
fn a_field_with_no_default_and_no_value_still_fails_n012() {
    let mut page = actor();
    let b = page.run_script("control name=act\n");
    match &b.blocks[0].status {
        Status::Error { code, message, tip } => {
            assert_eq!(code, "N012", "{message}");
            assert!(message.contains("what"), "{message}");
            assert!(!tip.is_empty(), "the refusal teaches");
        }
        s => panic!("{s:?}"),
    }
    let b = page.run_script("expect state=n value=0\n");
    assert!(!b.failed(), "{}", batch_text(&b));
}

/// A field the command gives a value for keeps it: the optional field's value reads as the inner
/// type, as any record field's does.
#[test]
fn an_optional_field_takes_a_value_written_on_the_command() {
    let mut page = actor();
    let b = page.run_script(
        "control name=act what=.reset wave=.sine bare=3\n\
         expect state=n value=1\n\
         expect state=colnone value=1\n\
         expect state=wavenone value=0\n\
         expect state=barenone value=0\n",
    );
    assert!(!b.failed(), "{}", batch_text(&b));
}
