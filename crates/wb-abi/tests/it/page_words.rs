//! The words the page core and the GPU leaf added in version 9: the 7-word request record, the
//! requests of kinds 8 to 20, the key events, the string-constant group and the messages the page
//! forwards between the instances without reading.

use wb_abi::schema::{self, event, key_mark, key_mods, request, save_outcome, span_kind, store_status, stride};
use wb_abi::{DecodeError, Frame, KeyEntry, KeyTable, LogEntry, LogTail, Request, RunDiag, RunSlots, abi_js};

fn round_trip(requests: Vec<Request>) -> Frame {
    let f = Frame {
        requests,
        ..Frame::default()
    };
    let mut bytes = Vec::new();
    f.encode(&mut bytes);
    assert_eq!(Frame::decode(&bytes), Ok(f.clone()));
    f
}

#[test]
fn the_request_record_is_seven_words_and_the_numbers_are_fixed() {
    assert_eq!(schema::VERSION, 15);
    assert_eq!(stride::REQUEST, 7);
    assert_eq!(span_kind::MARK, 9);
    let kinds: Vec<(&str, u32)> = request::ALL.to_vec();
    for (name, n) in [
        ("STORAGE_GET", 8),
        ("STORAGE_SET", 9),
        ("MARK", 10),
        ("KEYS", 11),
        ("FRAMES", 12),
        ("STEP", 13),
        ("LOG", 14),
        ("SLOTS", 15),
        ("MORE", 16),
        ("OPEN", 17),
        ("GPU_PROGRAM", 18),
        ("GPU_DRAW", 19),
        ("GPU_READ", 20),
        ("LOCKED", 21),
        ("REPORT", 22),
    ] {
        assert!(kinds.contains(&(name, n)), "{name} = {n}");
    }
    // CANCEL_RUN is retired (the session leaf): an edit no longer stops the run worker, and 5 is no kind.
    assert!(kinds.iter().all(|(name, n)| *name != "CANCEL_RUN" && *n != 5));
    assert_eq!((event::KEY_DOWN, event::KEY_UP, event::BLUR), (14, 15, 16));
    assert_eq!(key_mods::ANY, 0xffff_ffff);
}

#[test]
fn an_empty_frame_with_one_request_is_seven_words_of_it() {
    let mut a = Vec::new();
    Frame::default().encode(&mut a);
    let mut b = Vec::new();
    Frame {
        requests: vec![Request::More],
        ..Frame::default()
    }
    .encode(&mut b);
    assert_eq!(b.len() - a.len(), 7 * 4);
}

#[test]
fn every_page_request_round_trips() {
    let f = round_trip(vec![
        Request::StorageGet {
            key: "k\u{e9}y".into(),
            tag: 4,
        },
        Request::StorageSet {
            key: "k".into(),
            bytes: vec![0, 255, 7],
        },
        Request::Mark {
            file: "a.bench".into(),
            start: 3,
            end: 9,
            hash: 0xdead_beef,
        },
        Request::Keys {
            bytes: vec![1, 2, 3, 4],
        },
        Request::Frames { on: true },
        Request::Frames { on: false },
        Request::Locked { on: true },
        Request::Locked { on: false },
        Request::Step { step: 5, moves: 2 },
        Request::Log { bytes: vec![9; 12] },
        Request::Slots { bytes: vec![8; 8] },
        Request::More,
        Request::Report { bytes: vec![7; 20] },
        Request::Open {
            label: "pkg".into(),
            pkg: 2,
            path: "dir/a.bench".into(),
        },
        Request::Download {
            name: "a.html".into(),
            mime: schema::mime::TEXT,
            bytes: vec![1],
            tag: 77,
        },
    ]);
    assert_eq!(f.requests.len(), 15);
}

#[test]
fn the_gpu_requests_round_trip() {
    round_trip(vec![
        Request::GpuProgram {
            id: 3,
            glsl: "#version 300 es\nvoid main() {}\n".into(),
            table: vec![1, 0, 0, 0],
        },
        Request::GpuDraw {
            program: 3,
            node: 1 << 24,
            width: 64,
            height: 32,
            words: vec![0x3f80_0000, 7, u32::MAX],
        },
        Request::GpuRead { node: 1 << 24, tag: 11 },
    ]);
}

#[test]
fn a_request_of_an_unknown_kind_is_refused() {
    let mut bytes = Vec::new();
    Frame {
        requests: vec![Request::More],
        ..Frame::default()
    }
    .encode(&mut bytes);
    let at = (schema::header::WORDS as usize + 1) * 4;
    bytes[at..at + 4].copy_from_slice(&99u32.to_le_bytes());
    assert_eq!(Frame::decode(&bytes), Err(DecodeError::Corrupt("request kind")));
}

#[test]
fn the_string_constants_are_in_the_generated_page_file() {
    assert_eq!(key_mark::ATTR, "data-wb-keys");
    assert_eq!((key_mark::OWN, key_mark::SLIDER), ("own", "slider"));
    let js = abi_js();
    assert!(
        js.contains(
            r#"export const KEY_MARK = Object.freeze({ ATTR: "data-wb-keys", OWN: "own", SLIDER: "slider" });"#
        )
    );
    assert!(js.contains("export const STORE_STATUS = Object.freeze({"));
    assert!(js.contains("export const SAVE_OUTCOME = Object.freeze({"));
    assert!(js.contains("export const KEY_MODS = Object.freeze({ ANY: 4294967295 });"));
    assert_ne!(store_status::FOUND, store_status::MISSING);
    assert_ne!(save_outcome::SAVED, save_outcome::REFUSED);
}

#[test]
fn a_log_tail_round_trips_and_a_cut_one_is_refused() {
    let t = LogTail {
        cut_to: 4,
        entries: vec![
            LogEntry {
                stamp: 1 << 40,
                kind: 2,
                name: "keys".into(),
                value: "{\"start\":1,\"del\":0,\"insert\":\"x\"}".into(),
            },
            LogEntry {
                stamp: 9,
                kind: 1,
                name: String::new(),
                value: "null".into(),
            },
        ],
    };
    assert_eq!(LogTail::decode(&t.encode()), Ok(t.clone()));
    let bytes = t.encode();
    assert!(LogTail::decode(&bytes[..bytes.len() - 2]).is_err());
    assert!(KeyTable::decode(&bytes).is_err(), "a log tail is not a key table");
}

#[test]
fn run_slots_round_trip() {
    let d = |m: &str| RunDiag {
        start: 1,
        end: 2,
        severity: schema::severity::WARNING,
        code: "W001".into(),
        message: m.into(),
        tip: String::new(),
    };
    let s = RunSlots {
        run: vec![d("a")],
        halted: vec![],
        tests: vec![d("b"), d("c")],
    };
    assert_eq!(RunSlots::decode(&s.encode()), Ok(s));
}

#[test]
fn a_key_table_round_trips() {
    let t = KeyTable {
        entries: vec![
            KeyEntry {
                code: "KeyZ".into(),
                key: "z".into(),
                mods: wb_abi::schema::mods::META,
            },
            KeyEntry {
                code: "ArrowLeft".into(),
                key: String::new(),
                mods: key_mods::ANY,
            },
        ],
    };
    assert_eq!(KeyTable::decode(&t.encode()), Ok(t));
    assert_eq!(KeyTable::decode(&KeyTable::default().encode()), Ok(KeyTable::default()));
}

/// `web/test/dom-keys.test.mjs` writes the same table by hand and reads it with `readKeyTable`.
#[test]
fn the_bytes_of_a_key_table_are_the_ones_the_page_reads() {
    let t = KeyTable {
        entries: vec![
            KeyEntry {
                code: "KeyZ".into(),
                key: "z".into(),
                mods: wb_abi::schema::mods::META,
            },
            KeyEntry {
                code: "ArrowLeft".into(),
                key: String::new(),
                mods: key_mods::ANY,
            },
        ],
    };
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../web/test/fixtures/key-table-bytes.hex"
    );
    let want = std::fs::read_to_string(path).unwrap_or_default();
    let got: String = t.encode().iter().map(|b| format!("{b:02x}")).collect();
    assert_eq!(got, want.trim());
}
