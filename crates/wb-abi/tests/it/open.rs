//! The `load_texts` buffer: one layout, written by the page (`encodeOpen` in `web/abi.js`, generated) and read by the core.

use wb_abi::{Doc, Open, PackageDoc};

fn sample() -> Open {
    Open {
        program: Some(("p.bench".into(), "let x = 1\n".into())),
        packages: vec![PackageDoc {
            label: "lens".into(),
            files: vec![
                Doc {
                    path: "a.bench".into(),
                    bytes: b"module".to_vec(),
                },
                Doc {
                    path: "d.bin".into(),
                    bytes: vec![0, 255, 7],
                },
            ],
        }],
    }
}

#[test]
fn an_open_round_trips() {
    let open = sample();
    assert_eq!(Open::decode(&open.encode()), Some(open));
    let none = Open {
        program: None,
        packages: Vec::new(),
    };
    assert_eq!(Open::decode(&none.encode()), Some(none));
}

#[test]
fn a_cut_or_padded_buffer_is_refused() {
    let bytes = sample().encode();
    for n in 0..bytes.len() {
        assert!(Open::decode(&bytes[..n]).is_none(), "cut at {n}");
    }
    let mut more = bytes.clone();
    more.push(0);
    assert!(Open::decode(&more).is_none(), "bytes left over");
    assert!(Open::decode(&[2]).is_none(), "a flag that is neither 0 nor 1");
}

#[test]
fn the_layout_is_pinned_so_the_pages_encoder_can_match_it() {
    // flag, name (len + bytes), text, package count, label, file count, path, bytes
    let open = Open {
        program: Some(("a".into(), "b".into())),
        packages: vec![PackageDoc {
            label: "l".into(),
            files: vec![Doc {
                path: "p".into(),
                bytes: vec![9],
            }],
        }],
    };
    let hex: String = open.encode().iter().map(|b| format!("{b:02x}")).collect();
    assert_eq!(
        hex,
        "01".to_owned()
            + "01000000"
            + "61"
            + "01000000"
            + "62"
            + "01000000"
            + "01000000"
            + "6c"
            + "01000000"
            + "01000000"
            + "70"
            + "01000000"
            + "09"
    );
}
