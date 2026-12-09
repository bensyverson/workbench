//! The open workbench as a set of texts under one history (leaf `V8AM34`): the retired JS core module's package-file
//! rules re-cut for a Bench package, and its one-history rule across the files.

use wb_core::texts::{Doc, MAX_SHOWN_BYTES, Open, PackageDoc, ReadOnly, Refused, Role, Texts};

const HASH: &str = "sha256-poCJyz7xME01rnlyZDYSje9b9xJ/drhcWTvv/tr8Y8g=";

fn manifest(modules: &[&str], examples: &[&str], refusals: &[(&str, &str)], files: &[&str]) -> String {
    let list = |xs: &[&str]| xs.iter().map(|x| format!("\"{x}\"")).collect::<Vec<_>>().join(", ");
    let refs = refusals
        .iter()
        .map(|(m, c)| format!("{{\"module\": \"{m}\", \"code\": \"{c}\"}}"))
        .collect::<Vec<_>>()
        .join(", ");
    let hashes = files
        .iter()
        .map(|f| format!("\"{f}\": \"{HASH}\""))
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        "{{\"name\": \"grammar\", \"version\": \"0.1.0\", \"modules\": [{}], \"examples\": [{}], \"refusals\": [{refs}], \"files\": {{{hashes}}}}}",
        list(modules),
        list(examples)
    )
}

fn doc(path: &str, bytes: &[u8]) -> Doc {
    Doc {
        path: path.into(),
        bytes: bytes.to_vec(),
    }
}

/// A package of every role: a module, an example, a refusal, a data file, a file of no kind, the manifest.
fn grammar() -> PackageDoc {
    let m = manifest(
        &["lang.bench"],
        &["ex.bench"],
        &[("bad.bench", "E010")],
        &["lang.bench", "ex.bench", "bad.bench", "table.json", "NOTES"],
    );
    PackageDoc {
        label: "grammar".into(),
        files: vec![
            doc("NOTES", b"notes\n"),
            doc("wb-package.json", m.as_bytes()),
            doc("table.json", b"{}\n"),
            doc("bad.bench", b"bench 1\n"),
            doc("ex.bench", b"bench 1\n"),
            doc("lang.bench", b"bench 1\nfn one() -> int { return 1 }\n"),
            doc(".DS_Store", b"junk"),
        ],
    }
}

fn program() -> Option<(String, String)> {
    Some(("main.bench".into(), "bench 1\nfn two() -> int { return 2 }\n".into()))
}

fn open(packages: Vec<PackageDoc>) -> Texts {
    Texts::open(Open {
        book: Vec::new(),
        program: program(),
        packages: packages.into_iter().map(crate::honest::honest).collect(),
    })
}

fn index(t: &Texts, path: &str) -> usize {
    (0..t.len())
        .find(|&i| t.get(i).unwrap().path == path)
        .unwrap_or_else(|| panic!("no text named {path}"))
}

fn text_of(t: &Texts, i: usize) -> String {
    t.get(i).unwrap().model.text.clone()
}

#[test]
fn the_program_comes_first_then_each_package_file_by_role_with_the_manifest_last() {
    let t = open(vec![grammar()]);
    let seen: Vec<(String, Role)> = (0..t.len())
        .map(|i| (t.get(i).unwrap().path.clone(), t.get(i).unwrap().role))
        .collect();
    assert_eq!(
        seen,
        vec![
            ("main.bench".into(), Role::Program),
            ("lang.bench".into(), Role::Module),
            ("ex.bench".into(), Role::Example),
            ("bad.bench".into(), Role::Refusal),
            ("table.json".into(), Role::Data),
            ("NOTES".into(), Role::Other),
            ("wb-package.json".into(), Role::Manifest),
        ],
        "dotfiles are never listed"
    );
    assert_eq!(t.shown(), 0);
    assert_eq!(t.get(1).unwrap().package.as_deref(), Some("grammar"));
}

#[test]
fn a_package_file_is_read_only_with_its_reason_and_the_others_are_not() {
    let mut files = grammar().files;
    // only what the manifest below lists: a held file it does not list would be K005, and the page refuses the package
    files.retain(|f| f.path == "lang.bench");
    let m = manifest(
        &["lang.bench", "gone.bench", "big.bench", "bin.bench", "nul.bench"],
        &[],
        &[],
        &["lang.bench", "gone.bench", "big.bench", "bin.bench", "nul.bench"],
    );
    files.retain(|f| f.path != "wb-package.json");
    files.push(doc("wb-package.json", m.as_bytes()));
    files.push(doc("big.bench", &vec![b'a'; MAX_SHOWN_BYTES + 1]));
    files.push(doc("bin.bench", &[0xff, 0xfe, 0x41]));
    files.push(doc("nul.bench", b"a\0b"));
    let t = open(vec![PackageDoc {
        label: "grammar".into(),
        files,
    }]);
    let why = |p: &str| t.get(index(&t, p)).unwrap().read_only;
    assert_eq!(why("wb-package.json"), Some(ReadOnly::Manifest));
    assert_eq!(why("gone.bench"), Some(ReadOnly::Missing));
    assert_eq!(why("big.bench"), Some(ReadOnly::Large));
    assert_eq!(why("bin.bench"), Some(ReadOnly::Binary));
    assert_eq!(why("nul.bench"), Some(ReadOnly::Binary));
    assert_eq!(why("lang.bench"), None);
    assert_eq!(why("main.bench"), None);
}

#[test]
fn a_file_of_exactly_the_limit_is_shown_and_editable() {
    let m = manifest(&["lim.bench"], &[], &[], &["lim.bench"]);
    let t = open(vec![PackageDoc {
        label: "p".into(),
        files: vec![
            doc("wb-package.json", m.as_bytes()),
            doc("lim.bench", &vec![b'a'; MAX_SHOWN_BYTES]),
        ],
    }]);
    let i = index(&t, "lim.bench");
    assert_eq!(t.get(i).unwrap().read_only, None);
    assert_eq!(text_of(&t, i).len(), MAX_SHOWN_BYTES);
}

#[test]
fn with_no_program_open_every_package_file_is_read_only() {
    let t = Texts::open(Open {
        book: Vec::new(),
        program: None,
        packages: vec![crate::honest::honest(grammar())],
    });
    assert!((0..t.len()).all(|i| t.get(i).unwrap().role != Role::Program));
    for i in 0..t.len() {
        let want = if t.get(i).unwrap().role == Role::Manifest {
            ReadOnly::Manifest
        } else {
            ReadOnly::NoProgram
        };
        assert_eq!(t.get(i).unwrap().read_only, Some(want), "{}", t.get(i).unwrap().path);
    }
}

#[test]
fn a_package_whose_manifest_is_refused_lists_every_file_it_could_hold_all_read_only() {
    let files = vec![
        doc("wb-package.json", b"this is not json"),
        doc("z.bench", b"bench 1\n"),
        doc("a/b.json", b"{}"),
        doc(".hidden", b"x"),
        doc("a.bench", b"bench 1\n"),
    ];
    let t = open(vec![PackageDoc {
        label: "broken".into(),
        files,
    }]);
    let seen: Vec<(String, Option<ReadOnly>)> = (1..t.len())
        .map(|i| (t.get(i).unwrap().path.clone(), t.get(i).unwrap().read_only))
        .collect();
    assert_eq!(
        seen,
        vec![
            ("a.bench".into(), Some(ReadOnly::ManifestRefused)),
            ("a/b.json".into(), Some(ReadOnly::ManifestRefused)),
            ("z.bench".into(), Some(ReadOnly::ManifestRefused)),
            ("wb-package.json".into(), Some(ReadOnly::Manifest)),
        ]
    );
    // A package with no manifest at all is the same.
    let t = open(vec![PackageDoc {
        label: "bare".into(),
        files: vec![doc("only.bench", b"bench 1\n")],
    }]);
    assert_eq!(t.get(1).unwrap().read_only, Some(ReadOnly::ManifestRefused));
}

#[test]
fn a_refused_edit_names_its_reason_and_moves_nothing() {
    let mut t = open(vec![grammar()]);
    let m = index(&t, "wb-package.json");
    assert!(t.show(m));
    let before = text_of(&t, m);
    assert_eq!(t.edit(0, 0, "x", 1.0), Err(Refused::ReadOnly(ReadOnly::Manifest)));
    assert_eq!(text_of(&t, m), before);
    assert_eq!(t.history().depths(), (0, 0), "a refusal is no step");
    assert!(t.replace_text("changed".into(), 7, 2.0).is_err());
    assert_eq!(text_of(&t, m), before);
}

#[test]
fn a_nul_or_an_edit_past_the_size_limit_is_refused_in_a_package_file_only() {
    let m = manifest(&["lim.bench"], &[], &[], &["lim.bench"]);
    let mut t = open(vec![PackageDoc {
        label: "p".into(),
        files: vec![
            doc("wb-package.json", m.as_bytes()),
            doc("lim.bench", &vec![b'a'; MAX_SHOWN_BYTES - 1]),
        ],
    }]);
    let i = index(&t, "lim.bench");
    t.show(i);
    assert_eq!(t.edit(0, 0, "a\0", 1.0), Err(Refused::Nul));
    assert_eq!(t.edit(0, 0, "aa", 1.0), Err(Refused::TooLarge));
    assert_eq!(t.history().depths(), (0, 0));
    assert_eq!(text_of(&t, i).len(), MAX_SHOWN_BYTES - 1);
    assert_eq!(t.edit(0, 0, "a", 2.0), Ok(()), "exactly the limit is allowed");
    // The Program has no such limit: it is not a package file.
    t.show(0);
    assert_eq!(t.edit(0, 0, "// a\0b\n", 4.0), Ok(()));
}

#[test]
fn a_range_off_a_character_boundary_is_refused_as_before() {
    let mut t = open(vec![]);
    t.edit(0, 0, "\u{1F600}", 0.0).unwrap();
    assert_eq!(t.edit(1, 1, "x", 1.0), Err(Refused::Range));
}

#[test]
fn crlf_is_kept_when_every_line_has_it_and_a_bom_is_kept() {
    let m = manifest(
        &["crlf.bench", "mixed.bench", "bom.bench"],
        &[],
        &[],
        &["crlf.bench", "mixed.bench", "bom.bench"],
    );
    let mut t = open(vec![PackageDoc {
        label: "p".into(),
        files: vec![
            doc("wb-package.json", m.as_bytes()),
            doc("crlf.bench", b"a\r\nb\r\n"),
            doc("mixed.bench", b"a\r\nb\n"),
            doc("bom.bench", b"\xEF\xBB\xBFa\n"),
        ],
    }]);
    let (crlf, mixed, bom) = (
        index(&t, "crlf.bench"),
        index(&t, "mixed.bench"),
        index(&t, "bom.bench"),
    );
    assert_eq!(text_of(&t, crlf), "a\nb\n", "the editor holds LF");
    assert_eq!(t.bytes(crlf), b"a\r\nb\r\n", "the file keeps its line endings");
    assert_eq!(
        t.bytes(mixed),
        b"a\r\nb\n",
        "a file of mixed endings is kept as it came"
    );
    t.show(crlf);
    t.edit(0, 0, "x", 1.0).unwrap();
    assert_eq!(t.bytes(crlf), b"xa\r\nb\r\n");
    // A newline typed into a CRLF file is a CRLF in its bytes.
    t.edit(1, 1, "\n", 2000.0).unwrap();
    assert_eq!(t.bytes(crlf), b"x\r\na\r\nb\r\n");
    assert_eq!(t.bytes(bom), b"\xEF\xBB\xBFa\n");
    t.show(bom);
    t.edit(2, 2, "z", 4000.0).unwrap();
    assert_eq!(t.bytes(bom), b"\xEF\xBB\xBFaz\n", "the byte order mark stays");
}

#[test]
fn a_draft_equal_but_for_line_endings_is_no_step() {
    let m = manifest(&["crlf.bench"], &[], &[], &["crlf.bench"]);
    let mut t = open(vec![PackageDoc {
        label: "p".into(),
        files: vec![doc("wb-package.json", m.as_bytes()), doc("crlf.bench", b"a\r\nb\r\n")],
    }]);
    let i = index(&t, "crlf.bench");
    t.show(i);
    t.replace_text("a\r\nb\r\n".into(), 6, 1.0).unwrap();
    t.replace_text("a\nb\n".into(), 4, 2.0).unwrap();
    assert_eq!(t.history().depths(), (0, 0));
    t.replace_text("a\r\nbc\r\n".into(), 4, 4.0).unwrap();
    assert_eq!(t.history().depths(), (1, 0));
    assert_eq!(t.bytes(i), b"a\r\nbc\r\n");
}

#[test]
fn a_step_that_changes_a_package_file_is_new_package_code_and_one_that_changes_the_program_is_not() {
    let mut t = open(vec![grammar()]);
    t.edit(0, 0, "// x\n", 0.0).unwrap();
    let top = t.history().top().unwrap();
    assert_eq!((top.files.clone(), top.package_code), (vec![0], false));
    let lang = index(&t, "lang.bench");
    t.show(lang);
    t.edit(0, 0, "// y\n", 20.0).unwrap();
    let top = t.history().top().unwrap();
    assert_eq!((top.files, top.package_code), (vec![lang], true));
    assert_ne!(top.id, 0);
}

#[test]
fn undo_and_redo_across_two_files_move_each_text_and_the_shown_file() {
    let mut t = open(vec![grammar()]);
    let lang = index(&t, "lang.bench");
    let (main0, lang0) = (text_of(&t, 0), text_of(&t, lang));
    t.edit(0, 0, "// program\n", 0.0).unwrap();
    t.show(lang);
    t.edit(0, 0, "// grammar\n", 200.0).unwrap();
    assert_eq!(t.shown(), lang);

    let u = t.undo(300.0).unwrap();
    assert_eq!(text_of(&t, lang), lang0);
    assert_eq!(t.shown(), lang);
    assert!(u.package_code, "taking back package code is new package code");
    assert!(u.step.is_some(), "the shown text changed by this step");

    // The next undo changes the Program, which is not shown: the shown file moves to it.
    let u = t.undo(310.0).unwrap();
    assert_eq!(text_of(&t, 0), main0);
    assert_eq!(t.shown(), 0, "the shown file follows the step");
    assert!(!u.package_code);

    t.redo(320.0).unwrap();
    assert_eq!(text_of(&t, 0), format!("// program\n{main0}"));
    assert_eq!(t.shown(), 0);
    let r = t.redo(330.0).unwrap();
    assert_eq!(text_of(&t, lang), format!("// grammar\n{lang0}"));
    assert_eq!(t.shown(), lang);
    assert!(r.package_code);
    assert!(t.redo(340.0).is_none());
}

#[test]
fn switching_files_closes_the_typing_run() {
    let mut t = open(vec![grammar()]);
    let lang = index(&t, "lang.bench");
    t.edit(0, 0, "a", 0.0).unwrap();
    t.show(lang);
    t.show(0);
    t.edit(1, 1, "b", 30.0).unwrap();
    assert_eq!(t.history().depths().0, 2, "the run before the switch does not take it");
}

#[test]
fn edits_for_several_files_are_one_step_and_one_undo_takes_them_all_back() {
    let mut t = open(vec![grammar()]);
    let lang = index(&t, "lang.bench");
    let ex = index(&t, "ex.bench");
    let before: Vec<String> = [0, lang, ex].iter().map(|&i| text_of(&t, i)).collect();
    // a package edit with the Program as one step (the live path: `Session::commit`'s)
    t.edit_files_alone(
        &[
            (0, 0, 0, "// one\n".into()),
            (lang, 0, 0, "// two\n".into()),
            (ex, 0, 0, "// three\n".into()),
        ],
        1.0,
    )
    .unwrap();
    let step = t.history().top().unwrap();
    assert_eq!(step.files, vec![0, lang, ex]);
    assert!(step.package_code);
    assert_eq!(t.history().depths(), (1, 0));
    assert_eq!(text_of(&t, lang), format!("// two\n{}", before[1]));
    t.undo(2.0).unwrap();
    let after: Vec<String> = [0, lang, ex].iter().map(|&i| text_of(&t, i)).collect();
    assert_eq!(after, before);
    t.redo(3.0).unwrap();
    assert_eq!(text_of(&t, ex), format!("// three\n{}", before[2]));
}

#[test]
fn edits_where_one_is_refused_move_nothing_at_all() {
    let mut t = open(vec![grammar()]);
    let lang = index(&t, "lang.bench");
    let man = index(&t, "wb-package.json");
    let before = (text_of(&t, 0), text_of(&t, lang), text_of(&t, man));
    let r = t.edit_files_alone(
        &[
            (0, 0, 0, "// new\n".into()),
            (lang, 0, 0, "// also\n".into()),
            (man, 0, 0, "{}".into()),
        ],
        1.0,
    );
    assert_eq!(
        r.map_err(|e| (e.file, e.reason)),
        Err((man, Refused::ReadOnly(ReadOnly::Manifest)))
    );
    assert_eq!(before, (text_of(&t, 0), text_of(&t, lang), text_of(&t, man)));
    assert_eq!(t.history().depths(), (0, 0));
    assert_eq!(
        t.edit_files_alone(&[(lang, 0, 0, "a\0".into())], 2.0)
            .map_err(|e| (e.file, e.reason)),
        Err((lang, Refused::Nul))
    );
    assert_eq!(
        t.edit_files_alone(&[(99, 0, 0, "x".into())], 2.0)
            .map_err(|e| (e.file, e.reason)),
        Err((99, Refused::Range))
    );
}

#[test]
fn each_step_has_an_id_and_the_same_text_again_is_a_new_step() {
    let mut t = open(vec![]);
    assert_eq!(t.step_id(), 0);
    t.edit(0, 0, "a", 0.0).unwrap();
    let first = t.step_id();
    assert_ne!(first, 0);
    t.undo(1.0).unwrap();
    assert_eq!(t.step_id(), 0);
    t.edit(0, 0, "a", 2.0).unwrap();
    assert_ne!(t.step_id(), first);
}

#[test]
fn opening_another_workbench_clears_the_history_and_never_reuses_an_id() {
    let mut t = open(vec![grammar()]);
    t.edit(0, 0, "x", 0.0).unwrap();
    let id = t.step_id();
    t.show(2);
    t.replace(Open {
        book: Vec::new(),
        program: program(),
        packages: vec![],
    });
    assert_eq!(t.history().depths(), (0, 0));
    assert_eq!(t.shown(), 0);
    assert_eq!(t.len(), 1);
    assert!(t.undo(2.0).is_none(), "an old step never edits the new text");
    t.edit(0, 0, "y", 3.0).unwrap();
    assert!(t.step_id() > id);
}

#[test]
fn a_composition_in_a_package_file_is_one_step_in_webkits_commit_order_too() {
    let mut t = open(vec![grammar()]);
    let lang = index(&t, "lang.bench");
    t.show(lang);
    t.replace_text(format!("a{}", text_of(&t, lang)), 1, 1.0).unwrap();
    t.undo(2.0).unwrap();
    let base = text_of(&t, lang);
    t.begin_composition();
    for (i, s) in ["n", "\u{306b}", "\u{65e5}\u{672c}\u{8a9e}"].iter().enumerate() {
        t.replace_text(format!("{s}{base}"), s.encode_utf16().count(), 10.0 + i as f64)
            .unwrap();
    }
    t.replace_text(base.clone(), 0, 20.0).unwrap();
    t.replace_text(format!("\u{65e5}\u{672c}\u{8a9e}{base}"), 3, 21.0)
        .unwrap();
    t.end_composition(22.0);
    assert_eq!(t.history().depths().0, 1);
    t.undo(30.0).unwrap();
    assert_eq!(text_of(&t, lang), base);
}

#[test]
fn every_text_keeps_its_own_window() {
    let mut t = open(vec![grammar()]);
    t.set_window(3, 9);
    t.show(2);
    assert_eq!(t.window(), (0, 120), "a text not yet looked at has the default window");
    t.set_window(10, 20);
    t.show(0);
    assert_eq!(t.window(), (3, 9));
}

#[test]
fn the_texts_load_through_one_encoded_buffer() {
    let open = Open {
        book: Vec::new(),
        program: program(),
        packages: vec![grammar()],
    };
    let bytes = open.encode();
    assert_eq!(Open::decode(&bytes), Some(open));
    assert_eq!(Open::decode(&bytes[..bytes.len() - 1]), None, "a cut buffer is refused");
    assert_eq!(Open::decode(&[]), None);
    let none = Open {
        book: Vec::new(),
        program: None,
        packages: vec![],
    };
    assert_eq!(Open::decode(&none.encode()), Some(none));
}

#[test]
fn only_bench_files_are_parsed_and_a_manifest_or_data_file_has_no_spans_or_findings() {
    let t = open(vec![grammar()]);
    for p in ["wb-package.json", "table.json", "NOTES"] {
        let m = &t.get(index(&t, p)).unwrap().model;
        assert!(m.spans.is_empty() && m.diags.is_empty(), "{p}");
    }
    assert!(!t.get(index(&t, "lang.bench")).unwrap().model.spans.is_empty());
}
