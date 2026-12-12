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

#[test]
fn drop_plays_the_file_on_an_element_that_takes_drops_as_a_person_would() {
    let mut p = page();
    let b = p.run_script(
        "drop label=\"drop here\" path=notes.txt\n\
         expect state=files value=1\n\
         expect state=name has=notes.txt\n",
    );
    assert!(!b.failed(), "{}", batch_text(&b));
    // a child of the drop target is part of it
    let b = p.run_script("drop el=board/zone/hint path=more.txt\nexpect state=files value=2\n");
    assert!(!b.failed(), "{}", batch_text(&b));
}

#[test]
fn drop_holds_the_controls_rules_and_needs_a_drop_target() {
    let mut p = page();
    let why = refusal(&p.run_script("drop el=board/zone path=data.bin\n"));
    assert!(why.contains("data.bin") && why.contains(".txt"), "{why}");
    let why = refusal(&p.run_script("drop el=board/out path=notes.txt\n"));
    assert!(why.contains("board/out") && why.contains("drop"), "{why}");
    let why = refusal(&p.run_script("drop el=board/zone path=notes.txt,more.txt\n"));
    assert!(why.contains("one file"), "{why}");
    let b = p.run_script("expect state=files value=0\n");
    assert!(!b.failed(), "{}", batch_text(&b));
}

#[test]
fn names_lists_the_drop_targets() {
    let mut p = page();
    let b = p.run_script("names\n");
    assert!(batch_text(&b).contains("board/zone"), "{}", batch_text(&b));
}

fn multi_page() -> Page {
    Page::open(program(include_str!("headless_file_multi.bench"))).with_files(|path| match path {
        "notes.txt" => Some(b"hello".to_vec()),
        "more.txt" => Some(b"!".to_vec()),
        "a,b.txt" => Some(b"c".to_vec()),
        "back\\slash.txt" => Some(b"d".to_vec()),
        _ => None,
    })
}

#[test]
fn a_pick_of_several_files_plays_them_all() {
    let mut p = multi_page();
    let b = p.run_script("pick input=rom path=notes.txt,more.txt\n");
    assert!(!b.failed(), "{}", batch_text(&b));
    let b = p.run_script("expect state=files value=2\nexpect state=name has=more.txt\n");
    assert!(!b.failed(), "{}", batch_text(&b));
}

#[test]
fn a_comma_in_a_file_name_is_written_as_an_escaped_comma() {
    let mut p = multi_page();
    let b = p.run_script("pick input=rom path=a\\,b.txt\n");
    assert!(!b.failed(), "{}", batch_text(&b));
    let b = p.run_script("expect state=files value=1\nexpect state=name has=a,b.txt\n");
    assert!(!b.failed(), "{}", batch_text(&b));
}

#[test]
fn an_unescaped_comma_still_separates_files() {
    let mut p = multi_page();
    // `a,b.txt` unescaped names `a` and `b.txt`: the first is no file, and the pick is refused
    let why = refusal(&p.run_script("pick input=rom path=a,b.txt\n"));
    assert!(why.contains("cannot read") && why.contains("`a`"), "{why}");
}

#[cfg(unix)]
#[test]
fn a_backslash_in_a_name_is_a_character_of_it_on_unix() {
    let mut p = multi_page();
    let b = p.run_script("pick input=rom path=back\\slash.txt\n");
    assert!(!b.failed(), "{}", batch_text(&b));
    // the whole path is the file's name, not the part after the backslash
    let b = p.run_script("expect state=files value=1\nexpect state=name has=back\\slash.txt\n");
    assert!(!b.failed(), "{}", batch_text(&b));
}

#[test]
fn media_says_what_the_place_reports_and_the_extension_still_counts() {
    // a browser may report another type than the extension names (Excel's for a `.csv`): the file is still taken
    let mut p = page();
    let b = p.run_script("pick input=rom path=notes.txt media=application/vnd.ms-excel\nexpect state=files value=1\n");
    assert!(!b.failed(), "{}", batch_text(&b));
}

#[test]
fn an_unreadable_path_says_where_a_relative_one_is_read_from() {
    let mut p = multi_page();
    let why = refusal(&p.run_script("pick input=rom path=no/such/file.txt\n"));
    assert!(why.contains("cannot read `no/such/file.txt`"), "{why}");
    assert!(why.contains("folder `wb run` was started in"), "{why}");
}

fn code_of(b: &wb_core::headless::Batch) -> String {
    match &b.blocks[0].status {
        Status::Error { code, .. } => code.clone(),
        s => panic!("expected a refusal: {s:?}"),
    }
}

#[test]
fn a_file_over_the_blob_cap_is_refused_with_its_size_and_the_cap_and_plays_nothing() {
    let over = wb_run::blobs::MAX_BLOB_BYTES + 1;
    let mut p = Page::open(program(READER)).with_files(move |path| match path {
        "huge.txt" => Some(vec![0; over as usize]),
        _ => None,
    });
    let b = p.run_script("pick input=rom path=huge.txt\n");
    assert_eq!(code_of(&b), "N028", "{}", batch_text(&b));
    let why = refusal(&b);
    assert!(
        why.contains(&over.to_string()) && why.contains(&(over - 1).to_string()),
        "{why}"
    );
    let b = p.run_script("expect state=files value=0\n");
    assert!(!b.failed(), "nothing half-played: {}", batch_text(&b));
}

#[test]
fn a_zero_byte_file_is_picked() {
    let mut p = Page::open(program(READER)).with_files(|path| (path == "empty.txt").then(Vec::new));
    let b = p.run_script("pick input=rom path=empty.txt\nexpect state=files value=1\n");
    assert!(!b.failed(), "{}", batch_text(&b));
}

#[test]
fn files_each_under_the_blob_cap_that_together_pass_the_record_cap_play_nothing() {
    // three files under the per-blob cap whose sum is over the record's; each is a lazily zeroed allocation no refusal reads
    let each = (wb_run::blobs::MAX_BLOB_BYTES - 1) as usize;
    assert!(3 * each as u64 > wb_run::blobs::MAX_RECORD_BLOB_BYTES);
    let mut p = Page::open(program(include_str!("headless_file_multi.bench"))).with_files(move |path| {
        let n = path.strip_suffix(".txt")?;
        (n.len() == 1).then(|| vec![0; each])
    });
    let b = p.run_script("pick input=rom path=a.txt,b.txt,c.txt\n");
    assert_eq!(code_of(&b), "N028", "{}", batch_text(&b));
    assert!(refusal(&b).contains("record"), "{}", refusal(&b));
    let b = p.run_script("expect state=files value=0\n");
    assert!(!b.failed(), "none of the three was played: {}", batch_text(&b));
}
