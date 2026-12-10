//! A commit that names a package file (leaf vv4Gs1, project/2026-12-07-package-file-writes-design.md): the editor core
//! applies a release's edits to whichever files they name, all of them as one undo step or none, and the box follows the
//! file it shows.

use wb_abi::Commit;
use wb_core::Session;
use wb_core::texts::{Doc, Open, PackageDoc};

const MAIN: &str = "bench 1\nuse lang { pi }\nfn one() -> int { return pi }\n";
const LANG: &str = "bench 1\nexport let pi = 3\n";
const LANG_PATH: &str = "lang/lang.bench";

fn doc(path: &str, text: &str) -> Doc {
    Doc {
        path: path.into(),
        bytes: text.as_bytes().to_vec(),
    }
}

fn opened() -> Session {
    let manifest = format!(
        "{{\"name\": \"lang\", \"version\": \"0.1.0\", \"modules\": [\"lang.bench\"], \"files\": {{\"lang.bench\": \"{}\"}}}}",
        wb_package::hash_bytes(LANG.as_bytes())
    );
    let mut s = Session::new().with_remote_runs();
    s.init();
    s.load_texts(
        Open {
            book: Vec::new(),
            program: Some(("main.bench".into(), MAIN.into())),
            packages: vec![PackageDoc {
                label: "lang".into(),
                files: vec![doc("wb-package.json", &manifest), doc("lang.bench", LANG)],
            }],
        },
        0.0,
    );
    s
}

fn hash_of(s: &str) -> u32 {
    wb_abi::text_hash(s.encode_utf16())
}

fn units(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

/// The index of the text `path` names in the picker.
fn index_of(s: &Session, path: &str) -> usize {
    (0..s.texts().len())
        .find(|&i| s.texts().get(i).is_some_and(|t| t.path == path))
        .expect("the text")
}

fn text_at(s: &Session, path: &str) -> String {
    s.texts().get(index_of(s, path)).expect("text").model.text.clone()
}

/// `3` becomes `4` in the package file.
fn on_lang() -> Commit {
    let at = LANG.find('3').unwrap() as u32;
    Commit {
        file: Some(LANG_PATH.into()),
        start: at,
        del: 1,
        text: units("4"),
        base_hash: hash_of(LANG),
    }
}

/// `pi` becomes `pi + 1` in the Program.
fn on_main() -> Commit {
    let at = MAIN.rfind("pi }").unwrap() as u32;
    Commit {
        file: None,
        start: at,
        del: 2,
        text: units("pi + 1"),
        base_hash: hash_of(MAIN),
    }
}

#[test]
fn a_commit_naming_a_package_file_writes_that_file_and_leaves_the_program() {
    let mut s = opened();
    let f = s.commit(&[on_lang()], 0, 1.0).expect("a frame");
    assert_eq!(text_at(&s, "lang.bench"), "bench 1\nexport let pi = 4\n");
    assert_eq!(text_at(&s, "main.bench"), MAIN);
    assert!(f.edit.is_none(), "the box shows the Program, which did not change");
    let files = s.texts().run_files();
    let lang = files
        .iter()
        .find(|f| f.path == LANG_PATH)
        .expect("the package file is sent");
    assert_eq!(
        lang.text(),
        Some("bench 1\nexport let pi = 4\n"),
        "the next job carries the written file"
    );
}

#[test]
fn the_box_showing_the_package_file_follows_the_commit() {
    let mut s = opened();
    let i = index_of(&s, "lang.bench");
    s.show_text(i, 0.5).expect("shown");
    let f = s.commit(&[on_lang()], 0, 1.0).expect("a frame");
    let step = f.edit.expect("the shown file's step");
    assert_eq!(
        (step.start as usize, step.del, step.text),
        (LANG.find('3').unwrap(), 1, units("4"))
    );
}

#[test]
fn an_undo_takes_back_a_package_files_commit_as_one_step() {
    let mut s = opened();
    s.commit(&[on_lang()], 0, 1.0).expect("a frame");
    s.undo(2.0).expect("undoes");
    assert_eq!(text_at(&s, "lang.bench"), LANG);
    s.redo(3.0).expect("redoes");
    assert_eq!(text_at(&s, "lang.bench"), "bench 1\nexport let pi = 4\n");
}

#[test]
fn a_commit_of_two_files_is_one_undo_step() {
    let mut s = opened();
    let f = s.commit(&[on_main(), on_lang()], 0, 1.0).expect("a frame");
    assert!(f.edit.is_some(), "the Program is shown and changed");
    assert!(text_at(&s, "main.bench").contains("return pi + 1"));
    assert!(text_at(&s, "lang.bench").contains("pi = 4"));
    s.undo(2.0).expect("undoes");
    assert_eq!(text_at(&s, "main.bench"), MAIN, "one undo takes back both");
    assert_eq!(text_at(&s, "lang.bench"), LANG);
}

#[test]
fn one_stale_file_drops_the_whole_commit_and_lists_it() {
    let mut s = opened();
    let mut stale = on_lang();
    stale.base_hash = hash_of("another text");
    let f = s
        .commit(&[on_main(), stale], 0, 1.0)
        .expect("a frame that lists the drop");
    assert!(f.edit.is_none(), "nothing is written");
    assert_eq!(text_at(&s, "main.bench"), MAIN);
    assert_eq!(text_at(&s, "lang.bench"), LANG);
    let listed = s
        .diagnostics()
        .into_iter()
        .filter(|e| e.code == wb_core::TIMELINE_DROPPED)
        .count();
    assert_eq!(listed, 1);
    // and a good one still applies
    assert!(s.commit(&[on_lang()], 0, 2.0).is_some());
    assert!(text_at(&s, "lang.bench").contains("pi = 4"));
}

#[test]
fn a_commit_naming_no_open_file_or_the_manifest_is_dropped() {
    let mut s = opened();
    let mut nowhere = on_lang();
    nowhere.file = Some("lang/other.bench".into());
    s.commit(&[nowhere], 0, 1.0).expect("a frame");
    let mut manifest = on_lang();
    manifest.file = Some("lang/wb-package.json".into());
    manifest.base_hash = hash_of(&text_at(&s, "wb-package.json"));
    manifest.start = 0;
    s.commit(&[manifest], 0, 1.0).expect("a frame");
    assert_eq!(text_at(&s, "lang.bench"), LANG);
    assert!(text_at(&s, "wb-package.json").starts_with("{\"name\""));
    assert_eq!(s.texts().history().depths().0, 0, "no step was made");
}
