//! A workbench's own edit of its texts (leaf vv4Gs1, project/2026-12-07-package-file-writes-design.md): a list of file
//! edits, one undo step, that the run worker writes and the editor core reads; the page passes the bytes on untouched.

use wb_abi::{Commit, Frame, decode_commits, encode_commits};

fn two() -> Vec<Commit> {
    vec![
        Commit {
            file: None,
            start: 3,
            del: 2,
            text: "55.0".encode_utf16().collect(),
            base_hash: 7,
        },
        Commit {
            file: Some("lensbench/lens.bench".into()),
            start: 0,
            del: 0,
            text: vec![0x61, 0xd83d, 0xde00],
            base_hash: 0xffff_ffff,
        },
    ]
}

#[test]
fn a_list_of_file_edits_round_trips() {
    let list = two();
    assert_eq!(decode_commits(&encode_commits(&list)), Some(list));
    assert_eq!(decode_commits(&encode_commits(&[])), Some(Vec::new()));
}

#[test]
fn a_cut_or_padded_list_is_refused() {
    let bytes = encode_commits(&two());
    for n in 0..bytes.len() {
        assert_eq!(decode_commits(&bytes[..n]), None, "cut at {n}");
    }
    let mut more = bytes.clone();
    more.push(0);
    assert_eq!(decode_commits(&more), None, "a byte left over");
}

#[test]
fn a_frame_carries_its_commits_and_their_move_count() {
    let f = Frame {
        commits: two(),
        commit_moves: 4,
        ..Frame::default()
    };
    let mut bytes = Vec::new();
    f.encode(&mut bytes);
    assert_eq!(Frame::decode(&bytes), Ok(f));
}

#[test]
fn the_page_reads_the_commits_as_bytes_it_passes_on() {
    let js = wb_abi::abi_js();
    assert!(
        js.contains("COMMITS_OFF") && js.contains("COMMITS_LEN"),
        "the header names them"
    );
    assert!(
        js.contains("commits: blob.slice("),
        "readFrame hands the bytes over as a copy"
    );
}
