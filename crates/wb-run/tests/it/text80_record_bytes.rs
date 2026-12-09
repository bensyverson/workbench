//! I7QMlM: a rebuild input's text is held shared in memory (`Input::text`), and the serialized record is the one it
//! always was: the entry's `value` is the text, whole, as a string, in the same bytes. The expected bytes below are
//! written by hand from the format (a log entry: `T`, `kind`, `name`, `value`, and `phase` only for a preview), not
//! read back from the code under test.

use crate::common::s;
use wb_base::{canonical, parse};
use wb_run::{Input, InputKind, Phase, RunLog, Text};

const TEXT: &str = "bench 1\nlet x = 1 // \"quoted\" \u{e9}\n";

fn log_of(inputs: Vec<Input>) -> String {
    canonical(
        &RunLog {
            program: "b".into(),
            seed: 7,
            inputs,
        }
        .to_json(),
    )
}

#[test]
fn a_rebuild_entry_serializes_its_text_whole_in_the_unchanged_bytes() {
    let bytes = log_of(vec![
        Input::rebuild_in(s(1, 2), "files-abc", TEXT),
        Input::rebuild(s(3, 1), TEXT).with_phase(Phase::Preview),
    ]);
    let entry = |t: &str, name: &str, phase: &str| {
        format!(
            r#"{{"T":"{t}","kind":"rebuild","name":"{name}",{phase}"value":"bench 1\nlet x = 1 // \"quoted\" é\n"}}"#
        )
    };
    let want = format!(
        r#"{{"format":"wb-run-log","inputs":[{},{}],"program":"b","seed":7}}"#,
        entry("1/2", "files-abc", ""),
        entry("3/1", "", r#""phase":"preview","#)
    );
    assert_eq!(bytes, want);
}

#[test]
fn a_rebuild_entry_read_back_holds_the_text_shared_and_writes_the_same_bytes() {
    let bytes = r#"{"format":"wb-run-log","inputs":[{"T":"1/2","kind":"rebuild","name":"files-abc","value":"bench 1\nlet x = 1 // \"quoted\" é\n"}],"program":"b","seed":7}"#;
    let log = RunLog::from_json(&parse(bytes).unwrap()).unwrap();
    let read = &log.inputs[0];
    assert_eq!(read.kind, InputKind::Rebuild);
    assert_eq!(read.text(), Some(&Text::new(TEXT)));
    assert_eq!(read.rebuild_source().as_deref(), Some(TEXT));
    assert_eq!(log_of(log.inputs), bytes);
    // a rebuild whose value is not a string is read as it was written, and written back the same
    let odd =
        r#"{"format":"wb-run-log","inputs":[{"T":"1/2","kind":"rebuild","name":"","value":7}],"program":"b","seed":7}"#;
    let log = RunLog::from_json(&parse(odd).unwrap()).unwrap();
    assert_eq!(log.inputs[0].text(), None);
    assert_eq!(log_of(log.inputs), odd);
}
