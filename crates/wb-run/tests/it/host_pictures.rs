//! `Decode` and `Encode` (bench/HOST.md `[host.decode]`): a picture's pixels and a file's bytes come back as logged
//! outcomes, so a replay reads the log and decodes nothing, and every engine takes the same ones.

use crate::common;
use common::{checked, json, s};
use wb_run::{EngineKind, Input, Outcome, Run, RunOptions, RunRecord, replay};

const FILTER: &str = r#"
use host { Blob, File, Picture, Decode, Decoded, Encode, Encoded }
record Ev { file: bool = false }
record State { shown: Picture? = none, sum: int = 0, packed: int = 0, first: int = 0 }
pub builder B { x: int = 0 }
pub language B {
  fn init(p: B) -> State { return State() }
  fn step(st: inout State, p: B, source: [File last 1], opens: inout [Decode max 1], opened: [Decoded max 1],
          packs: inout [Encode max 1], packed: [Encoded max 1]) {
    for f in source { opens.push(Decode(blob: f.blob, fit: 2)) }
    for d in opened {
      match d {
        .done(request, picture) => {
          st.shown = picture
          st.sum = picture.width * 100 + picture.height * 10 + int(picture.rgba[5])
          packs.push(Encode(picture: picture, format: .jpeg, quality: 50))
        }
        .refused(request, why) => { st.sum = -1 }
        .failed(request, why) => { st.sum = -2 }
      }
    }
    for e in packed {
      match e {
        .done(request, bytes) => {
          st.packed = bytes.count * 1000 + request.picture.rgba.count
          st.first = int(bytes[0])
        }
        .refused(request, why) => { st.packed = -1 }
        .failed(request, why) => { st.packed = -2 }
      }
    }
  }
}
pub let b = B()
"#;

fn file_event() -> Input {
    let (hash, size) = bench_rt::blob::put(b"a picture's file".to_vec());
    Input::event(
        s(1, 1),
        "source",
        json(&format!(
            r#"{{"name": "a.png", "media": "image/png", "blob": {{"size": "{size}", "hash": "{hash}"}}}}"#
        )),
    )
}

fn play(engine: EngineKind) -> (String, RunRecord) {
    let options = RunOptions {
        engine,
        c: Some(common::c_backend()),
        ..RunOptions::default()
    };
    let mut run = Run::start(checked(FILTER), "b", options).unwrap();
    run.input(file_event()).unwrap();
    run.run_until(s(1, 1)).unwrap();
    let asked = run.take_requests().remove(0);
    assert_eq!(asked.port, "opens");
    assert_eq!(asked.bytes(&["blob", "hash"]).unwrap().as_slice(), b"a picture's file");
    run.answer(&asked, &Outcome::decoded(2, 1, vec![1, 2, 3, 4, 5, 6, 7, 8]));
    run.run_until(s(2, 1)).unwrap();
    let asked = run.take_requests().remove(0);
    assert_eq!(asked.port, "packs");
    assert_eq!(
        asked.bytes(&["picture", "rgba"]).unwrap().as_slice(),
        [1, 2, 3, 4, 5, 6, 7, 8]
    );
    run.answer(&asked, &Outcome::encoded(vec![255, 216, 255]));
    run.run_until(s(3, 1)).unwrap();
    assert_eq!(run.engine().used, engine, "{:?}", run.engine());
    (wb_base::canonical(&run.state_json()), run.record())
}

#[test]
fn a_decoded_picture_and_an_encoded_file_reach_the_step_and_replay_from_the_record_alone() {
    let (state, record) = play(EngineKind::default());
    assert!(state.contains(r#""sum":216"#), "{state}");
    assert!(state.contains(r#""packed":3008"#), "{state}");
    assert!(state.contains(r#""first":255"#), "{state}");
    let record_json = record.to_json();
    let text = wb_base::canonical(&record_json);
    for bytes in [&[1u8, 2, 3, 4, 5, 6, 7, 8][..], &[255, 216, 255], b"a picture's file"] {
        let hash = wb_base::sha256_hex(bytes);
        assert!(
            text.contains(&format!(r#""{hash}":""#)),
            "the record holds the blob: {text}"
        );
    }
    let record = RunRecord::from_json(&record_json).unwrap();
    let again = replay(checked(FILTER), &record, RunOptions::default()).unwrap();
    assert!(again.diverged.is_none(), "{:?}", again.diverged);
    assert_eq!(wb_base::canonical(&again.run.state_json()), state);
}

#[test]
fn every_engine_takes_the_same_pictures() {
    let (want, _) = play(EngineKind::Tree);
    for engine in [EngineKind::Ir, EngineKind::Lir, EngineKind::C] {
        assert_eq!(play(engine).0, want, "{engine:?}");
    }
}
