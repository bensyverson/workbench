//! Review probes for `RlpcJ2` (asking a model, headless).

use crate::run_fetch::{Dir, out};

/// One ask for each of `n` documents.
const ASKER: &str = r#"bench 1
use host { Model, Ask, Answered }
use view { Node, View, el, text }

let ai: Model = Model()

record Go { n: int = 0 }
record State { said: String = "", got: int = 0 }
pub builder Asker { x: int = 0 }
pub language Asker {
  fn init(p: Asker) -> State { return State() }
  fn step(st: inout State, p: Asker, go: [Go max 4], asks: inout [Ask max 800], got: [Answered max 800]) {
    for g in go {
      for i in 0 ..< g.n { asks.push(Ask(to: ai, messages: [.(from: .user, text: "doc {i}")])) }
    }
    for a in got {
      match a {
        .done(request, answer) => { st.got += 1
          if st.got < 3 { st.said = st.said + "|" + answer.text } }
        .refused(request, why) => st.said = st.said + "|refused {why}"
        .failed(request, why) => st.said = st.said + "|failed " + why
      }
    }
  }
  fn text(st: State, p: Asker) -> String { return st.said }
}
pub let asker = Asker()

pub ui Asker {
  /// Ask
  control go = .record
  /// Board
  fn board(st: State, p: Asker, v: View) -> Node { return el(.div, .(), [text(st.said)]) }
}
"#;

/// A classifier given many documents at once: every ask must get one outcome.
#[test]
fn many_asks_in_one_command_end_without_an_outcome() {
    let d = Dir::new("revd-many");
    d.put("asker.bench", ASKER);
    d.put(
        "any.json",
        &format!(
            "[{}]",
            vec![r#"{"request":"ask","outcome":"done","text":"y"}"#; 700].join(",")
        ),
    );
    let o = d.wb(
        &["run", "asker.bench", "--responses", "any.json"],
        "control name=go n=700\n",
    );
    let text = out(&o);
    println!("{:?} {}", o.status.code(), &text[text.len().saturating_sub(700)..]);
    assert_eq!(o.status.code(), Some(0));
}

#[test]
fn record_without_default_fields_replays_but_answers_no_ask() {
    let d = Dir::new("revd-omit");
    d.put("asker.bench", ASKER);
    d.ok(
        &["run", "asker.bench"],
        "respond to=asks outcome=done text=hello\ncontrol name=go n=1\nrecord file=rec.json\n",
    );
    let rec = d.read("rec.json");
    println!("{rec}");
    let mut cut = rec.clone();
    for field in [
        "\"model\":\"\",",
        "\"sources\":[],",
        "\"tokensIn\":null,",
        "\"tokensOut\":null,",
    ] {
        cut = cut.replace(field, "");
    }
    assert_ne!(cut, rec, "nothing was cut");
    d.put("cut.json", &cut);
    let replay = d.wb(&["bench", "play", "asker.bench", "--replay", "cut.json"], "");
    println!("replay {:?} {}", replay.status.code(), out(&replay));
    let o = d.wb(
        &["run", "asker.bench", "--responses", "cut.json"],
        "control name=go n=1\nexpect text=asker value=\"|hello\"\n",
    );
    println!("run {:?} {}", o.status.code(), out(&o));
    assert_eq!(o.status.code(), Some(0));
}
