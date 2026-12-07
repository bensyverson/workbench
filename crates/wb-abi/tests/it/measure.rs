//! The page's text measuring: a batched ask (strings with their face) and the widths that answer it, and
//! the request that carries the ask in a frame (version 6). The page reads the ask and writes the answer with
//! the generated `readMeasure` and `encodeWidths` (`web/abi.js`).

use wb_abi::schema::{self, request};
use wb_abi::{Ask, Frame, MeasureAnswer, MeasureDecodeError, MeasureJob, Request, abi_js};

fn job() -> MeasureJob {
    MeasureJob {
        job: 9,
        asks: vec![
            Ask {
                face: "400 11px monospace".into(),
                text: "name".into(),
            },
            Ask {
                face: "700 11px monospace".into(),
                text: "n\u{e4}me \u{1F600}".into(),
            },
            Ask {
                face: "400 11px monospace".into(),
                text: String::new(),
            },
        ],
    }
}

#[test]
fn an_ask_and_its_answer_round_trip() {
    let j = job();
    assert_eq!(MeasureJob::decode(&j.encode()), Ok(j));
    let a = MeasureAnswer {
        job: 9,
        widths: vec![24.5, 40.0, 0.0],
    };
    assert_eq!(MeasureAnswer::decode(&a.encode()), Ok(a));
    let none = MeasureJob { job: 1, asks: vec![] };
    assert_eq!(MeasureJob::decode(&none.encode()), Ok(none));
}

#[test]
fn an_ask_is_not_an_answer_and_a_short_or_trailing_message_is_refused() {
    let j = job().encode();
    assert!(MeasureAnswer::decode(&j).is_err());
    let a = MeasureAnswer {
        job: 1,
        widths: vec![1.0],
    }
    .encode();
    assert!(MeasureJob::decode(&a).is_err());
    assert_eq!(MeasureJob::decode(&j[..j.len() - 1]), Err(MeasureDecodeError::Short));
    let mut more = j.clone();
    more.extend_from_slice(&[0, 0, 0, 0]);
    assert_eq!(
        MeasureJob::decode(&more),
        Err(MeasureDecodeError::Corrupt("trailing bytes"))
    );
    let mut old = j;
    old[0] = 5;
    assert_eq!(MeasureJob::decode(&old), Err(MeasureDecodeError::Version(5)));
}

#[test]
fn a_frame_carries_one_measure_request() {
    let j = job();
    let f = Frame {
        requests: vec![Request::Measure {
            job: 9,
            bytes: j.encode(),
        }],
        ..Frame::default()
    };
    let mut bytes = Vec::new();
    f.encode(&mut bytes);
    let back = Frame::decode(&bytes).expect("decodes");
    assert_eq!(back.requests, f.requests);
    assert_eq!(schema::request::ALL.iter().filter(|(n, _)| *n == "MEASURE").count(), 1);
    assert_eq!(request::MEASURE, 6);
}

#[test]
fn the_bytes_are_the_layout_the_page_writes_and_reads() {
    // web/test/measure.test.mjs builds the same ask by hand
    let j = MeasureJob {
        job: 9,
        asks: vec![Ask {
            face: "f".into(),
            text: "x".into(),
        }],
    };
    let mut want: Vec<u8> = [wb_abi::schema::VERSION, 1, 9, 1, 1, 1]
        .iter()
        .flat_map(|w| w.to_le_bytes())
        .collect();
    want.extend_from_slice(&[b'f', b'x', 0, 0]);
    assert_eq!(j.encode(), want);
    let a = MeasureAnswer {
        job: 9,
        widths: vec![1.5],
    };
    let mut want: Vec<u8> = [wb_abi::schema::VERSION, 2, 9, 1]
        .iter()
        .flat_map(|w| w.to_le_bytes())
        .collect();
    want.extend_from_slice(&1.5f32.to_le_bytes());
    assert_eq!(a.encode(), want);
}

#[test]
fn the_page_reads_the_ask_and_writes_the_answer() {
    let js = abi_js();
    assert!(js.contains("export function readMeasure("), "{js}");
    assert!(js.contains("export function encodeWidths("), "{js}");
}
