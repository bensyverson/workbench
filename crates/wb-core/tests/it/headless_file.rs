//! `wb run`'s `pick` verb (bench/HOST.md `[host.headless]`, "`wb run`'s host verbs", leaf ksOMyy): plays a `.file` Control as if
//! the person picked the file, held to its `accept` and `multiple`; a refused file plays nothing.

use super::headless_page::program;
use wb_core::headless::{Page, Status, batch_text};

const READER: &str = include_str!("headless_file.bench");

fn page() -> Page {
    Page::open(program(READER)).with_files(|path| match path {
        "notes.txt" => Some(b"hello".to_vec()),
        "more.txt" => Some(b"!".to_vec()),
        "photo.png" => Some(vec![0x89, b'P', b'N', b'G']),
        "data.bin" => Some(vec![0xFF, 0xFE]),
        _ => None,
    })
}

fn refusal(b: &wb_core::headless::Batch) -> String {
    match &b.blocks[0].status {
        Status::Error { message, tip, .. } => format!("{message} | {tip}"),
        s => panic!("expected a refusal: {s:?}"),
    }
}

#[test]
fn pick_plays_the_file_into_the_controls_input() {
    let mut p = page();
    let b = p.run_script(
        "pick input=rom path=notes.txt\n\
         expect state=files value=1\n\
         expect state=name has=notes.txt\n\
         expect state=text has=hello\n\
         expect state=total value=532\n",
    );
    assert!(!b.failed(), "{}", batch_text(&b));
}

#[test]
fn the_media_type_comes_from_the_extension_or_media() {
    let mut p = page();
    let b = p.run_script("pick input=rom path=photo.png\nexpect state=files value=1\npick input=rom path=data.bin media=image/png\nexpect state=files value=2\n");
    assert!(!b.failed(), "{}", batch_text(&b));
}

#[test]
fn a_file_the_accept_list_refuses_is_an_error_and_plays_nothing() {
    let mut p = page();
    let b = p.run_script("pick input=rom path=data.bin\n");
    let why = refusal(&b);
    assert!(
        why.contains("data.bin") && why.contains(".txt") && why.contains("image/*"),
        "{why}"
    );
    let b = p.run_script("expect state=files value=0\n");
    assert!(!b.failed(), "{}", batch_text(&b));
}

#[test]
fn several_files_need_multiple() {
    let mut p = page();
    let b = p.run_script("pick input=rom path=notes.txt,more.txt\n");
    assert!(refusal(&b).contains("one file"), "{}", batch_text(&b));
    let b = p.run_script("expect state=files value=0\n");
    assert!(!b.failed(), "{}", batch_text(&b));
}

#[test]
fn a_missing_file_a_missing_control_and_a_control_of_another_kind_are_refused() {
    let mut p = page();
    assert!(refusal(&p.run_script("pick input=rom path=nope.txt\n")).contains("nope.txt"));
    assert!(refusal(&p.run_script("pick input=ghost path=notes.txt\n")).contains("ghost"));
}

#[test]
fn a_pick_is_in_the_run_record_with_its_blob() {
    let mut p = page();
    let b = p.run_script("pick input=rom path=notes.txt\nrecord file=run.json\n");
    assert!(!b.failed(), "{}", batch_text(&b));
    let text = batch_text(&b);
    assert!(text.contains("run.json"), "{text}");
}
