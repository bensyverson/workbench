//! The session over several texts (leaf `V8AM34`): one shown at a time, one history, and the
//! diagnostics as the retired JS core module's slots.

use wb_abi::{Frame, Request};
use wb_base::Severity;
use wb_core::Session;
use wb_core::diagnostics::{Entry, RunSlots};
use wb_core::texts::{Doc, Open, PackageDoc, Role};

const MAIN: &str = "bench 1\nfn one() -> int { return 1 }\n";
const HASH: &str = "sha256-poCJyz7xME01rnlyZDYSje9b9xJ/drhcWTvv/tr8Y8g=";

fn doc(path: &str, text: &str) -> Doc {
    Doc {
        path: path.into(),
        bytes: text.as_bytes().to_vec(),
    }
}

fn package() -> PackageDoc {
    let manifest = format!(
        "{{\"name\": \"lang\", \"version\": \"0.1.0\", \"modules\": [\"lang.bench\"], \"files\": {{\"lang.bench\": \"{HASH}\"}}}}"
    );
    crate::honest::honest(PackageDoc {
        label: "lang".into(),
        files: vec![
            doc("wb-package.json", &manifest),
            doc("lang.bench", "bench 1\nlet pi = 3\n"),
        ],
    })
}

fn open() -> Open {
    Open {
        book: Vec::new(),
        program: Some(("main.bench".into(), MAIN.into())),
        packages: vec![package()],
    }
}

fn units(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn opened() -> (Session, Frame) {
    let mut s = Session::new().with_remote_runs();
    s.init();
    let f = s.load_texts(open(), 0.0);
    (s, f)
}

fn window_text(f: &Frame) -> String {
    String::from_utf16_lossy(&f.window.text)
}

fn runs(f: &Frame) -> usize {
    f.requests.iter().filter(|r| matches!(r, Request::Run { .. })).count()
}

fn e(code: &str, message: &str) -> Entry {
    Entry::new("run", code, Severity::Error, message, "")
}

#[test]
fn a_session_opens_several_texts_and_shows_the_program_first() {
    let (s, f) = opened();
    assert_eq!(window_text(&f), MAIN);
    assert_eq!(f.text_hash, wb_abi::text_hash(MAIN.encode_utf16()));
    let names: Vec<(&str, Role)> = (0..s.texts().len())
        .map(|i| (s.texts().get(i).unwrap().path.as_str(), s.texts().get(i).unwrap().role))
        .collect();
    assert_eq!(
        names,
        [
            ("main.bench", Role::Program),
            ("lang.bench", Role::Module),
            ("wb-package.json", Role::Manifest),
        ]
    );
}

#[test]
fn choosing_a_text_shows_it_and_every_frame_carries_the_shown_texts_hash_and_window_only() {
    let (mut s, _) = opened();
    let f = s.show_text(1, 1.0).expect("a text to show");
    assert_eq!(window_text(&f), "bench 1\nlet pi = 3\n");
    assert_eq!(f.text_hash, wb_abi::text_hash("bench 1\nlet pi = 3\n".encode_utf16()));
    assert_eq!(f.text_len, 19);
    assert_eq!(s.text_units(), units("bench 1\nlet pi = 3\n"));
    assert!(s.show_text(9, 2.0).is_none(), "no such text");
    // Frames carry the window of the shown text only.
    let f = s.set_window(1, 2);
    assert_eq!(window_text(&f), "let pi = 3\n");
    let back = s.show_text(0, 3.0).unwrap();
    assert_eq!(window_text(&back), MAIN, "the Program's own window is kept");
}

#[test]
fn choosing_another_text_replaces_the_boxs_text_and_puts_the_caret_at_its_start() {
    let (mut s, first) = opened();
    assert!(first.edit.is_none(), "opening leaves the box to the page's own load");
    let f = s.show_text(1, 1.0).expect("a text to show");
    let step = f.edit.expect("the box holds the Program: its whole text is replaced");
    assert_eq!(
        (step.start, step.del, step.caret),
        (0, MAIN.encode_utf16().count() as u32, 0)
    );
    assert_eq!(String::from_utf16_lossy(&step.text), "bench 1\nlet pi = 3\n");
    // an edit of the shown text is the box's own: no replacement rides with it
    let f = s.edit(0, 0, &units("// b\n"), 2.0).unwrap();
    assert!(f.edit.is_none());
    // choosing the shown text again changes nothing in the box
    let f = s.show_text(1, 3.0).unwrap();
    assert!(f.edit.is_none());
    // and back: the box held the edited package file
    let f = s.show_text(0, 4.0).unwrap();
    let step = f.edit.expect("replaces");
    assert_eq!(step.del, 24);
}

#[test]
fn an_edit_lands_in_the_shown_text_and_undo_across_files_moves_the_shown_one() {
    let (mut s, _) = opened();
    s.edit(0, 0, &units("// a\n"), 10.0).unwrap();
    s.show_text(1, 20.0).unwrap();
    s.edit(0, 0, &units("// b\n"), 30.0).unwrap();
    assert_eq!(s.step().unwrap().files, vec![1]);
    assert!(s.step().unwrap().package_code);

    let f = s.undo(40.0).expect("undo");
    assert_eq!(window_text(&f), "bench 1\nlet pi = 3\n");
    let step = f.edit.expect("the editor applies the step to the shown text");
    assert_eq!((step.start, step.del), (0, 5));

    // The next step is in the Program, which is not shown.
    let f = s.undo(50.0).expect("undo");
    assert_eq!(window_text(&f), MAIN);
    let step = f
        .edit
        .expect("the shown text is another: the frame replaces the box's whole text");
    assert_eq!((step.start, step.del, step.caret), (0, 19, 0));
    assert_eq!(String::from_utf16_lossy(&step.text), MAIN);
    assert_eq!(f.text_hash, wb_abi::text_hash(MAIN.encode_utf16()));
    assert_eq!(s.texts().shown(), 0);
    let f = s.redo(60.0).expect("redo");
    assert_eq!(window_text(&f), format!("// a\n{MAIN}"));
}

#[test]
fn a_step_that_changes_a_package_file_takes_a_new_run_at_the_settle() {
    let (mut s, f) = opened();
    assert_eq!(runs(&f), 0);
    let f = s.tick(300.0).unwrap();
    assert_eq!(runs(&f), 1, "opening runs the Program");
    s.show_text(1, 400.0).unwrap();
    s.edit(0, 0, &units("// b\n"), 410.0).unwrap();
    let f = s.tick(700.0).unwrap();
    assert_eq!(runs(&f), 1, "a package edit asks for a run");
}

#[test]
fn the_run_job_is_the_programs_text_whichever_text_is_shown() {
    let (mut s, _) = opened();
    s.show_text(1, 1.0).unwrap();
    let f = s.tick(400.0).unwrap();
    let job = f
        .requests
        .iter()
        .find_map(|r| match r {
            Request::Run { bytes, .. } => Some(wb_abi::RunJob::decode(bytes).unwrap()),
            _ => None,
        })
        .expect("a run");
    assert_eq!((job.name.as_str(), job.text.as_str()), ("main.bench", MAIN));
}

#[test]
fn packages_alone_have_no_program_to_run() {
    let mut s = Session::new().with_remote_runs();
    s.init();
    s.load_texts(
        Open {
            book: Vec::new(),
            program: None,
            packages: vec![package()],
        },
        0.0,
    );
    let f = s.tick(500.0);
    assert!(f.is_none_or(|f| runs(&f) == 0));
}

#[test]
fn the_load_slot_lists_each_texts_parser_findings_and_describes_the_text_in_force() {
    let (mut s, _) = opened();
    assert!(s.diagnostics().is_empty());
    s.show_text(1, 1.0).unwrap();
    // "let pi = " then nothing: a parse error in the package file.
    s.edit(18, 18, &units("let = \n"), 10.0).unwrap();
    let list = s.diagnostics();
    assert!(!list.is_empty(), "the package file's finding is listed");
    assert!(list.iter().all(|d| d.file.as_deref() == Some("lang.bench")));
    assert!(list.iter().all(|d| d.line.is_some()));
    // An undo puts the earlier text in force, and the slot describes that text.
    s.undo(20.0).unwrap();
    assert!(s.diagnostics().is_empty());
    s.redo(30.0).unwrap();
    assert!(!s.diagnostics().is_empty());
    // Another workbench replaces what loading found.
    s.load_texts(open(), 40.0);
    assert!(s.diagnostics().is_empty());
}

#[test]
fn the_shown_package_files_own_findings_are_what_the_frame_underlines() {
    let (mut s, _) = opened();
    s.show_text(1, 1.0).unwrap();
    let f = s.edit(18, 18, &units("let = \n"), 10.0).unwrap();
    assert!(!f.diags.is_empty());
    let f = s.show_text(0, 20.0).unwrap();
    assert!(f.diags.is_empty(), "the Program's own list, which has none");
}

#[test]
fn a_run_workers_slots_are_written_together_and_told_once_in_slot_order() {
    let (mut s, _) = opened();
    let first = s.notify_diagnostics();
    assert_eq!(first, Some(vec![]), "the first notice always tells, empty or not");
    assert_eq!(s.notify_diagnostics(), None);
    s.report_host(vec![e("HOST", "reported")]);
    s.run_slots(
        RunSlots {
            tests: vec![e("T1", "a test failed")],
            halted: vec![e("H004", "stopped")],
            run: vec![e("R1", "a note"), e("R2", "another")],
        },
        50.0,
    );
    let told = s.notify_diagnostics().expect("one notice for the whole change");
    let codes: Vec<&str> = told.iter().map(|d| d.code.as_str()).collect();
    assert_eq!(codes, ["HOST", "T1", "H004", "R1", "R2"]);
    assert_eq!(s.notify_diagnostics(), None);
    let codes: Vec<String> = s.diagnostics().into_iter().map(|d| d.code).collect();
    assert_eq!(codes, ["HOST", "T1", "H004", "R1", "R2"]);
}

#[test]
fn opening_another_workbench_drops_tests_halts_and_the_run_but_keeps_the_hosts_problems() {
    let (mut s, _) = opened();
    s.report_host(vec![e("HOST", "reported")]);
    s.run_slots(
        RunSlots {
            tests: vec![e("T1", "t")],
            halted: vec![e("H004", "h")],
            run: vec![e("R1", "r")],
        },
        1.0,
    );
    s.load_texts(open(), 2.0);
    let codes: Vec<String> = s.diagnostics().into_iter().map(|d| d.code).collect();
    assert_eq!(codes, ["HOST"]);
    // `load` (one document) is another workbench too.
    s.run_slots(
        RunSlots {
            tests: vec![e("T1", "t")],
            ..RunSlots::default()
        },
        3.0,
    );
    s.load("x.bench", &units(MAIN), 4.0);
    assert_eq!(s.diagnostics().len(), 1);
}

#[test]
fn one_document_is_a_set_of_one_with_the_old_behavior() {
    let mut s = Session::new();
    s.init();
    let f = s.load("a.bench", &units(MAIN), 0.0);
    assert_eq!(s.texts().len(), 1);
    assert_eq!(window_text(&f), MAIN);
    s.edit(8, 8, &units("x"), 1.0).unwrap();
    assert_eq!(s.step().unwrap().files, vec![0]);
    assert!(!s.step().unwrap().package_code);
    assert!(s.undo(2.0).is_some());
    assert!(s.undo(3.0).is_none());
}

fn first_job(f: &Frame) -> wb_abi::RunJob {
    f.requests
        .iter()
        .find_map(|r| match r {
            Request::Run { bytes, .. } => Some(wb_abi::RunJob::decode(bytes).unwrap()),
            _ => None,
        })
        .expect("a run")
}

#[test]
fn the_run_job_carries_each_packages_modules_as_files_named_by_package_and_path() {
    let (mut s, _) = opened();
    let job = first_job(&s.tick(400.0).unwrap());
    let files: Vec<(&str, &str)> = job
        .files
        .iter()
        .map(|f| (f.path.as_str(), f.text().expect("text")))
        .collect();
    // the module, then the manifest the package's Tests plan from (`sources_of` leaves it out of what `use` loads)
    assert_eq!(files.len(), 2, "{files:?}");
    assert_eq!(files[0], ("lang/lang.bench", "bench 1\nlet pi = 3\n"));
    assert_eq!(files[1].0, "lang/wb-package.json");
}

#[test]
fn a_program_that_uses_a_package_checks_and_runs_with_the_jobs_files() {
    let main = "bench 1\nuse lang { pi }\nfn one() -> f64 { return pi() }\n";
    let mut s = Session::new().with_remote_runs();
    s.init();
    let mut lang = package();
    lang.files[1] = doc("lang.bench", "bench 1\nexport fn pi() -> f64 { return 3.0 }\n");
    let lang = crate::honest::honest(lang);
    s.load_texts(
        Open {
            book: Vec::new(),
            program: Some(("main.bench".into(), main.into())),
            packages: vec![lang],
        },
        0.0,
    );
    let job = first_job(&s.tick(400.0).unwrap());
    let report = wb_core::run::run_job(&job, None);
    assert!(report.diags.is_empty(), "the package is found: {:?}", report.diags);
    assert_eq!(report.outcome, wb_abi::RunOutcome::Value("3".into()));
}

#[test]
fn a_book_in_a_pages_docs_is_neither_a_program_nor_a_package_file_and_is_read_apart() {
    let docs = r##"[
        {"name": "main.bench", "text": "bench 1\n"},
        {"name": "book/quick-start.md", "text": "# T\n", "role": "book"},
        {"name": "book/story.json", "text": "[]", "role": "book"}
    ]"##;
    let open = wb_core::texts::open_from_docs(docs).expect("docs");
    assert_eq!(open.program, Some(("main.bench".to_owned(), "bench 1\n".to_owned())));
    assert!(open.packages.is_empty());
    assert_eq!(
        wb_core::texts::book_from_docs(docs),
        Some(vec![
            ("book/quick-start.md".to_owned(), "# T\n".to_owned()),
            ("book/story.json".to_owned(), "[]".to_owned())
        ])
    );
    assert_eq!(
        wb_core::texts::book_from_docs(r#"[{"name": "a", "text": "b"}]"#),
        Some(Vec::new())
    );
    assert_eq!(wb_core::texts::book_from_docs("not json"), None);
}

#[test]
fn a_single_file_pages_docs_open_as_the_program_and_its_packages() {
    let docs = r#"[
        {"name": "main.bench", "text": "bench 1\n"},
        {"name": "wb-package.json", "text": "{}", "package": "lang"},
        {"name": "lang.bench", "text": "bench 1\nlet pi = 3\n", "package": "lang"}
    ]"#;
    let open = wb_core::texts::open_from_docs(docs).expect("docs");
    assert_eq!(open.program, Some(("main.bench".to_owned(), "bench 1\n".to_owned())));
    assert_eq!(
        open.packages,
        vec![PackageDoc {
            label: "lang".into(),
            files: vec![doc("wb-package.json", "{}"), doc("lang.bench", "bench 1\nlet pi = 3\n")],
        }]
    );
    assert_eq!(wb_core::texts::open_from_docs("not json"), None);
    assert_eq!(wb_core::texts::open_from_docs(r#"[{"name": 3}]"#), None);
}
