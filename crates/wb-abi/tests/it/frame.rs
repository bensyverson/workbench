//! The frame round-trips, refuses what it cannot read, and `web/abi.js` is the generator's output.

use wb_abi::schema::{self, event, flags, mime, severity, span_kind};
use wb_abi::{DecodeError, Diag16, EditStep, Frame, Patch, Performer, Request, Span16, Window, abi_js, text_hash};

fn full() -> Frame {
    Frame {
        flags: flags::STALE | flags::COMPOSING,
        text_len: 11,
        text_hash: 0x4352_dda5,
        nlines: 3,
        window: Window {
            lo: 1,
            hi: 3,
            line_starts: vec![4, 8, 11],
            text: "ab\u{1F600}\nx".encode_utf16().collect(),
        },
        spans: vec![
            Span16 {
                start: 4,
                end: 6,
                kind: span_kind::KEYWORD,
            },
            Span16 {
                start: 7,
                end: 8,
                kind: span_kind::NUMBER,
            },
        ],
        diags: vec![Diag16 {
            start: 5,
            end: 6,
            code: 12,
            severity: severity::ERROR,
            message: "caf\u{e9} is not a thing".into(),
        }],
        patches: vec![
            Patch::Create {
                id: 1,
                parent: 0,
                svg: false,
                tag: "div".into(),
            },
            Patch::Create {
                id: 2,
                parent: 1,
                svg: true,
                tag: "circle".into(),
            },
            Patch::Attr {
                id: 2,
                name: "r".into(),
                value: "3".into(),
            },
            Patch::Text {
                id: 1,
                text: "h\u{e9}llo".into(),
            },
            Patch::Listen {
                id: 1,
                event: event::CLICK,
            },
            Patch::Editor { id: 3, parent: 1 },
            Patch::Clear { id: 1 },
            Patch::Remove { id: 2 },
        ],
        requests: vec![
            Request::Timer { ms: 250 },
            Request::Decode {
                bytes: vec![1, 2, 3],
                fit: 800,
                tag: 7,
            },
            Request::Encode {
                rgba: vec![9; 8],
                width: 2,
                height: 1,
                format: 1,
                quality: 90,
                tag: 8,
            },
            Request::Download {
                name: "a.html".into(),
                mime: mime::HTML,
                bytes: vec![0, 1, 255, 60],
                tag: 3,
            },
            Request::NeedWasm,
            Request::Console {
                severity: schema::severity::NOTE,
                line: "a.bench 3:1 WB007 a note".into(),
            },
            Request::Book {
                url: "wb:control?name=a&press=go".into(),
            },
            Request::BookRefused {
                message: "the run has no action `a`".into(),
            },
        ],
        edit: Some(EditStep {
            start: 3,
            del: 2,
            text: vec![0x61, 0xd83d, 0xde00],
            caret: 6,
        }),
        commits: vec![wb_abi::Commit {
            file: Some("pkg/a.bench".into()),
            start: 1,
            del: 0,
            text: vec![0x62],
            base_hash: 9,
        }],
        commit_moves: 5,
        undo_depth: 2,
        redo_depth: 1,
        panic: Some("boom".into()),
    }
}

#[test]
fn a_full_frame_round_trips_and_is_whole_words() {
    let f = full();
    let mut bytes = Vec::new();
    f.encode(&mut bytes);
    assert_eq!(bytes.len() % 4, 0);
    assert_eq!(Frame::decode(&bytes), Ok(f));
}

#[test]
fn an_empty_frame_is_a_header_and_one_line_start() {
    let mut bytes = Vec::new();
    Frame::default().encode(&mut bytes);
    assert_eq!(bytes.len(), (schema::header::WORDS as usize + 1) * 4);
    assert_eq!(Frame::decode(&bytes), Ok(Frame::default()));
}

#[test]
fn encode_clears_the_buffer_it_is_given() {
    let mut bytes = vec![9; 100];
    Frame::default().encode(&mut bytes);
    assert_eq!(bytes.len(), (schema::header::WORDS as usize + 1) * 4);
}

#[test]
fn decode_refuses_other_versions_short_input_and_bad_records() {
    let mut bytes = Vec::new();
    full().encode(&mut bytes);
    let mut other = bytes.clone();
    other[0] = 99;
    assert_eq!(Frame::decode(&other), Err(DecodeError::Version(99)));
    assert_eq!(Frame::decode(&bytes[..bytes.len() - 8]), Err(DecodeError::Short));
    assert_eq!(Frame::decode(&[]), Err(DecodeError::Short));
    let mut bad_op = Vec::new();
    Frame {
        patches: vec![Patch::Clear { id: 1 }],
        ..Frame::default()
    }
    .encode(&mut bad_op);
    let at = (schema::header::WORDS as usize + 1) * 4;
    bad_op[at] = 99;
    assert_eq!(Frame::decode(&bad_op), Err(DecodeError::Corrupt("opcode")));
}

#[test]
fn every_table_value_is_distinct_within_its_group() {
    for table in [
        schema::header::ALL,
        schema::flags::ALL,
        schema::span_kind::ALL,
        schema::request::ALL,
        schema::performer::ALL,
        schema::event::ALL,
        schema::op::ALL,
    ] {
        let mut seen: Vec<u32> = table.iter().map(|t| t.1).collect();
        seen.sort_unstable();
        seen.dedup();
        assert_eq!(seen.len(), table.len(), "{table:?}");
    }
    assert_eq!(schema::PATCH_ARGS.len(), schema::op::ALL.len());
    // Header indices are the table positions: 0..WORDS.
    for (i, (name, v)) in schema::header::ALL.iter().enumerate() {
        assert_eq!(*v as usize, i, "{name}");
    }
}

#[test]
fn decode_returns_an_error_for_counts_that_overflow() {
    for (word, value) in [
        (schema::header::N_SPANS, 0x6000_0000u32),
        (schema::header::N_DIAGS, 0x4000_0000),
        (schema::header::N_REQUESTS, 0x4000_0000),
        (schema::header::WIN_HI, u32::MAX),
    ] {
        let mut bytes = Vec::new();
        Frame::default().encode(&mut bytes);
        let at = word as usize * 4;
        bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
        let r = std::panic::catch_unwind(|| Frame::decode(&bytes));
        assert!(matches!(r, Ok(Err(_))), "header word {word} = {value:#x}");
    }
}

#[test]
fn web_abi_js_is_the_generators_output() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../web/abi.js");
    let committed = std::fs::read_to_string(path).unwrap_or_default();
    assert!(
        committed == abi_js(),
        "web/abi.js is stale. Regenerate it: cargo run -p wb-abi --example gen_abi > web/abi.js"
    );
}

#[test]
fn the_text_hash_is_fnv_1a_over_utf16_units() {
    assert_eq!(text_hash(std::iter::empty()), 0x811c_9dc5);
    assert_eq!(text_hash("a".encode_utf16()), 0xe40c_292c);
    assert_eq!(text_hash("ab\u{1F600}\nx".encode_utf16()), 0x4352_dda5);
}

#[test]
fn a_code_word_keeps_the_letter_and_the_number() {
    use wb_abi::{pack_code, unpack_code};
    assert_ne!(pack_code("W001"), pack_code("A001"));
    for c in ["E012", "A013", "W001", "W002"] {
        assert_eq!(unpack_code(pack_code(c)), c);
    }
    assert_eq!(pack_code(""), 0);
    assert_eq!(unpack_code(0), "");
    assert_eq!(pack_code("W001") & 0xff_ffff, 1);
}

/// A request handed over says which performer it is for, and a listing names its server.
#[test]
fn a_perform_says_its_performer_and_a_listing_round_trips() {
    let perform = |by, call: &str| Request::Perform {
        tag: 7,
        by,
        bytes: vec![1],
        call: call.into(),
    };
    let requests = vec![
        perform(Performer::Fetch, ""),
        perform(Performer::Ask, "{}"),
        perform(Performer::Tool, "{}"),
        Request::ListTools {
            tag: 9,
            server: "Desk\u{e9}".into(),
        },
    ];
    let frame = Frame {
        requests: requests.clone(),
        ..Frame::default()
    };
    let mut bytes = Vec::new();
    frame.encode(&mut bytes);
    assert_eq!(Frame::decode(&bytes).expect("a frame").requests, requests);
}

/// A question for a key names the file, the origin and the secret, and never a value.
#[test]
fn a_question_for_a_key_and_a_word_to_forget_a_files_round_trip() {
    let requests = vec![
        Request::ForgetKeys {
            file: "my app \u{e9}.bench".into(),
        },
        Request::AskKey {
            tag: 11,
            file: "my app \u{e9}.bench".into(),
            origin: "https://a.example:8443".into(),
            secret: "a_key-2".into(),
        },
    ];
    let frame = Frame {
        requests: requests.clone(),
        ..Frame::default()
    };
    let mut bytes = Vec::new();
    frame.encode(&mut bytes);
    assert_eq!(Frame::decode(&bytes).expect("a frame").requests, requests);
    assert!(abi_js().contains("export const KEY_VALUE = Object.freeze({ MIN: 8, MAX: 8192 });"));
}
