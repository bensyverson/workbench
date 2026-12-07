//! The editor core's key table (`wb_abi::KeyTable`, the `KEYS` request): Undo and Redo outside the editor, for the page
//! shortcuts a person reaches for when focus is in the view after a drag. The page matches a key against the table and
//! sends the matched `KEY_DOWN`; the core undoes or redoes the history and answers with the step, as an undo does.

use wb_abi::schema::{event, key_mods, mods};
use wb_abi::{Event, Frame, KeyTable, Request};
use wb_core::Session;

fn units(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn table_of(f: &Frame) -> Vec<KeyTable> {
    f.requests
        .iter()
        .filter_map(|r| match r {
            Request::Keys { bytes } => Some(KeyTable::decode(bytes).expect("a table")),
            _ => None,
        })
        .collect()
}

fn key(kind: u32, code: &str, held: u32) -> Event {
    Event {
        node: 0,
        target: 0,
        kind,
        mods: held,
        pointer: 0,
        x: 0.0,
        y: 0.0,
        box_w: 0.0,
        box_h: 0.0,
        value: code.to_owned(),
        under: vec![],
    }
}

fn typed() -> Session {
    let mut s = Session::new();
    s.init();
    s.load("a.bench", &units("bench 1\n"), 0.0);
    for (i, c) in ["a", "b", "c"].iter().enumerate() {
        s.edit(8 + i, 8 + i, &units(c), i as f64).unwrap();
    }
    s
}

#[test]
fn init_publishes_the_table_once_and_a_later_frame_does_not() {
    let mut s = Session::new();
    let f = s.init();
    let tables = table_of(&f);
    assert_eq!(tables.len(), 1, "one KEYS request in the first frame");
    let f = s.load("a.bench", &units("bench 1\n"), 0.0);
    assert!(table_of(&f).is_empty(), "a table is sent when it changes");
}

#[test]
fn the_table_holds_undo_and_redo_with_cmd_or_ctrl_by_letter_then_physical_key() {
    let mut s = Session::new();
    let [table] = <[KeyTable; 1]>::try_from(table_of(&s.init())).expect("one");
    let mut got: Vec<(String, String, u32)> = table
        .entries
        .iter()
        .map(|e| (e.code.clone(), e.key.clone(), e.mods))
        .collect();
    got.sort();
    let z = |m| ("KeyZ".to_owned(), "z".to_owned(), m);
    let mut want = vec![
        z(mods::META),
        z(mods::CTRL),
        z(mods::META | mods::SHIFT),
        z(mods::CTRL | mods::SHIFT),
    ];
    want.sort();
    assert_eq!(got, want);
    assert!(table.entries.iter().all(|e| e.mods != key_mods::ANY));
}

#[test]
fn a_matched_undo_key_undoes_and_carries_the_edit_step_and_redo_puts_it_back() {
    let mut s = typed();
    let f = s.key(&key(event::KEY_DOWN, "KeyZ", mods::META), 10.0).expect("a frame");
    let step = f.edit.expect("an undo carries its step");
    assert_eq!((step.start, step.del), (8, 3));
    assert_eq!((f.undo_depth, f.redo_depth), (0, 1));
    let f = s
        .key(&key(event::KEY_DOWN, "KeyZ", mods::CTRL | mods::SHIFT), 11.0)
        .expect("a frame");
    assert_eq!(f.edit.expect("a redo carries its step").text, units("abc"));
    assert_eq!((f.undo_depth, f.redo_depth), (1, 0));
}

#[test]
fn the_page_s_match_decides_the_key_not_the_code() {
    // a layout that puts z on the physical Y key: the page matched by letter and sent the code it saw
    let mut s = typed();
    let f = s.key(&key(event::KEY_DOWN, "KeyY", mods::CTRL), 10.0).expect("undone");
    assert_eq!(f.redo_depth, 1);
}

#[test]
fn nothing_to_undo_or_a_key_that_is_not_history_answers_nothing() {
    let mut s = Session::new();
    s.init();
    s.load("a.bench", &units("bench 1\n"), 0.0);
    assert!(
        s.key(&key(event::KEY_DOWN, "KeyZ", mods::META), 1.0).is_none(),
        "an empty history"
    );
    assert!(
        s.key(&key(event::KEY_DOWN, "KeyZ", mods::SHIFT | mods::META), 1.0)
            .is_none()
    );
    let mut s = typed();
    assert!(
        s.key(&key(event::KEY_UP, "KeyZ", mods::META), 1.0).is_none(),
        "a key-up"
    );
    assert!(s.key(&key(event::KEY_DOWN, "KeyZ", 0), 1.0).is_none(), "a bare z");
    assert!(
        s.key(&key(event::KEY_DOWN, "KeyZ", mods::ALT | mods::META), 1.0)
            .is_none()
    );
    assert!(s.key(&key(event::POINTER_DOWN, "", mods::META), 1.0).is_none());
    assert_eq!(s.texts().model().text, "bench 1\nabc", "none of them touched the text");
}
