//! The JS page's draft-losing and silent-stall defects (v1 triage, leaf h3qCQx part 1), re-cut
//! against the Rust page core. THE RULE: the page never loses a person's draft text, and a failure
//! is always said in words the person sees, never silent and never a stuck "loading". Each probe
//! names the behaviour it guards; a `red_probe_` names the leaf it is red for.

use wb_abi::schema::job_kind;
use wb_abi::{Frame, Patch, Request, RunFile, RunJob};
use wb_core::Session;
use wb_core::run::run_job;
use wb_core::session_run::{SessionRun, Taken};
use wb_core::texts::{Doc, Open, PackageDoc, ReadOnly, Refused, Texts};

const HASH: &str = "sha256-poCJyz7xME01rnlyZDYSje9b9xJ/drhcWTvv/tr8Y8g=";

const DOC_A: &str = "bench 1\nfn one() -> int { return 1 }\n";
const DOC_B: &str = "bench 1\nfn two() -> int { return 2 }\n";

fn units(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn texts(f: &Frame) -> Vec<String> {
    f.patches
        .iter()
        .filter_map(|p| match p {
            Patch::Text { text, .. } | Patch::TextNode { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

fn job_of(f: &Frame) -> Option<RunJob> {
    f.requests.iter().find_map(|r| match r {
        Request::Run { bytes, .. } => Some(RunJob::decode(bytes).expect("a job")),
        _ => None,
    })
}

fn doc(path: &str, text: &str) -> Doc {
    Doc {
        path: path.into(),
        bytes: text.as_bytes().to_vec(),
    }
}

/// A package of two module files and a manifest listing them, hashes made honest.
fn lang_package() -> PackageDoc {
    let manifest = format!(
        "{{\"name\": \"lang\", \"version\": \"0.1.0\", \"modules\": [\"lang.bench\", \"other.bench\"], \"files\": {{\"lang.bench\": \"{HASH}\", \"other.bench\": \"{HASH}\"}}}}"
    );
    crate::honest::honest(PackageDoc {
        label: "lang".into(),
        files: vec![
            doc("wb-package.json", &manifest),
            doc("lang.bench", "bench 1\nlet pi = 3\n"),
            doc("other.bench", "bench 1\nlet extra = 7\n"),
        ],
    })
}

fn open() -> Open {
    Open {
        book: Vec::new(),
        program: Some(("main.bench".into(), DOC_A.into())),
        packages: vec![lang_package()],
    }
}

fn opened_remote(doc: &str) -> Session {
    let mut s = Session::new().with_remote_runs();
    s.init();
    s.load("a.bench", &units(doc), 0.0);
    s
}

fn index(t: &Texts, path: &str) -> usize {
    (0..t.len())
        .find(|&i| t.get(i).unwrap().path == path)
        .unwrap_or_else(|| panic!("no text named {path}"))
}

fn text_of(t: &Texts, path: &str) -> String {
    t.get(index(t, path)).unwrap().model.text.clone()
}

// ---- FEyabd: a refused Apply loses the person's draft ----------------------------------------

/// A refused Apply is all-or-none and moves nothing: the drafts the person holds stay in the texts,
/// and the refusal comes back as a `Refused` for the page to say, never a silent ok.
#[test]
fn a_refused_apply_keeps_every_draft() {
    let mut t = Texts::open(open());
    let (lang, other) = (index(&t, "lang.bench"), index(&t, "other.bench"));
    // the person's draft: one package file edited and held in the texts
    assert!(
        t.apply_drafts(vec![(lang, "bench 1\nlet mine = 1\n".into())], 1.0)
            .is_ok()
    );
    let held = text_of(&t, "lang.bench");
    // Apply all where one draft is refused (a NUL in a package file): nothing moves anywhere
    let r = t.apply_drafts(
        vec![
            (other, "bench 1\nlet fine = 2\n".into()),
            (lang, "bench 1\nlet \0 = 0\n".into()),
        ],
        2.0,
    );
    assert_eq!(r, Err(Refused::Nul), "the refusal is answered, not swallowed");
    assert_eq!(
        text_of(&t, "lang.bench"),
        held,
        "a refused Apply keeps the person's draft"
    );
    assert_eq!(
        text_of(&t, "other.bench"),
        "bench 1\nlet extra = 7\n",
        "and all-or-none: the good draft of the same call did not land"
    );
}

/// The same at the session's edge: a whole-text write the shown text refuses (the read-only
/// manifest) changes nothing — the text keeps what it held, so the box's text is never replaced
/// with a text in force the person did not write.
#[test]
fn a_refused_replace_text_keeps_the_shown_text() {
    let mut s = Session::new().with_remote_runs();
    s.init();
    s.load_texts(open(), 0.0);
    let at = index(s.texts(), "wb-package.json");
    s.show_text(at, 1.0).unwrap();
    let before = s.texts().get(at).unwrap().model.text.clone();
    s.replace_text(&units("junk edit\n"), 0, 2.0);
    assert_eq!(
        s.texts().get(at).unwrap().model.text,
        before,
        "a refused text changes nothing: the shown file keeps what it held"
    );
    // and the refusal itself is an answer, not a silent ok
    let mut t = Texts::open(open());
    t.show(index(&t, "wb-package.json"));
    assert_eq!(
        t.replace_text("junk edit\n".into(), 0, 2.0),
        Err(Refused::ReadOnly(ReadOnly::Manifest))
    );
}

// ---- kneUDq, uZn7hb: a load that fails must not leave the page saying loading ------------------

/// A buffer that is not a workbench is refused before the session hears it: the page answers with
/// the refusal code (wb-wasm's BAD_TEXTS) and calls nothing else, so the old text stands, the old
/// run out is not stopped, and its report still paints.
#[test]
fn a_load_that_is_not_a_workbench_reaches_nothing_and_stops_no_run() {
    assert!(
        Open::decode(b"not a workbench at all").is_none(),
        "the failure is an answer the page can say, not a throw into the page"
    );
    let mut s = opened_remote(DOC_A);
    let job = job_of(&s.tick(300.0).expect("due")).expect("a run request");
    // the refused load happened "before" this point at the page's edge; the session saw nothing
    let f = s
        .apply_report(&run_job(&job, None).encode())
        .unwrap()
        .expect("the run out is still current: a failed load stopped nothing");
    assert!(texts(&f).iter().any(|t| t == "1"), "{:?}", texts(&f));
    assert_eq!(
        String::from_utf16_lossy(&s.text_units()),
        DOC_A,
        "the text in force is the old one, kept"
    );
}

/// A run that cannot answer is a stop said in words on the frame, with the person's draft kept:
/// the page never reads "loading" for good (kneUDq), and an unreadable report says so too.
#[test]
fn a_run_that_cannot_answer_is_a_stop_said_in_words_and_keeps_the_draft() {
    let mut s = opened_remote(DOC_A);
    s.edit(0, 0, &units("// my draft\n"), 10.0).unwrap();
    let job = job_of(&s.tick(300.0).expect("due")).unwrap();
    let f = s
        .run_failed(job.job, "the run worker died")
        .expect("the run out is current");
    let said = texts(&f).join("\n");
    assert!(
        said.contains("the run worker died"),
        "the stop is said in words the person sees: {said}"
    );
    assert_eq!(
        String::from_utf16_lossy(&s.text_units()),
        format!("// my draft\n{DOC_A}"),
        "the draft is kept through the failure"
    );
    assert!(s.run_unreadable().is_none(), "nothing is out any more");
    // the unreadable-report path answers the same way
    let mut s2 = opened_remote(DOC_A);
    s2.tick(300.0).unwrap();
    let f2 = s2.run_unreadable().expect("a stop, not a status that never clears");
    assert!(
        texts(&f2).join("\n").contains("unreadable"),
        "an unreadable report says so: {:?}",
        texts(&f2)
    );
    assert_eq!(String::from_utf16_lossy(&s2.text_units()), DOC_A);
}

// ---- vYDMiX: an Apply made while another workbench is opening is lost without a word ------------

/// An edit made while another workbench's run is out is never lost: it stays in the texts, the old
/// document's late report paints nothing over the new one, and the edit's own job follows and paints.
#[test]
fn an_edit_made_while_another_workbench_opens_is_kept_and_paints() {
    let mut s = opened_remote(DOC_A);
    let job1 = job_of(&s.tick(300.0).unwrap()).unwrap();
    // another workbench opens while job1 is out
    s.load_texts(
        Open {
            program: Some(("b.bench".into(), DOC_B.into())),
            ..Open::default()
        },
        400.0,
    );
    let job2 = job_of(&s.tick(700.0).expect("due")).expect("the new document asks for a run");
    assert_eq!(job2.job, job1.job + 1);
    // the old document's answer arrives late: dropped, painting nothing over the new workbench
    assert_eq!(
        s.apply_report(&run_job(&job1, None).encode()).unwrap(),
        None,
        "a stale report never paints"
    );
    assert_eq!(String::from_utf16_lossy(&s.text_units()), DOC_B);
    // a person's edit lands on the new workbench while its run is out: kept, and its job follows
    s.edit(8, 8, &units("// typed during the open\n"), 800.0).unwrap();
    let job3 = job_of(&s.tick(1100.0).expect("due")).expect("the edit settles into a job");
    let edited_b = "bench 1\n// typed during the open\nfn two() -> int { return 2 }\n".to_string();
    assert!(job3.text == edited_b, "{:?}", job3.text);
    let f = s
        .apply_report(&run_job(&job3, None).encode())
        .unwrap()
        .expect("the current report paints");
    assert!(texts(&f).iter().any(|t| t == "2"), "{:?}", texts(&f));
    assert_eq!(
        String::from_utf16_lossy(&s.text_units()),
        edited_b,
        "nothing of the person's edit is lost"
    );
}

// ---- 45JHYc: Apply all overwrites a file that changed under its draft --------------------------

/// RED PROBE. The rule (Ben, h3qCQx): neither text is lost and it is said. `apply_drafts` records
/// no base for a draft, so a draft whose file changed under it applies over the change in silence.
#[test]
#[ignore = "red probe for h3qCQx: apply_drafts has no record of what a draft was made on, so Apply all puts it over a file that changed under it with no word (Ben must rule: refuse, or apply and say)"]
fn red_probe_apply_all_over_a_file_that_changed_under_its_draft() {
    let mut t = Texts::open(open());
    let lang = index(&t, "lang.bench");
    // a person drafts lang.bench from the text as delivered...
    let draft = "bench 1\nlet pi = 4\n".to_string();
    // ...and the file changes under the draft: another Apply writes a new version in its place
    assert!(
        t.apply_drafts(vec![(lang, "bench 1\nlet pi = 99\nlet note = 1\n".into())], 1.0)
            .is_ok()
    );
    // Apply all now puts the draft over the change. The settled rule is that neither text is
    // lost and it is said; today it is a silent overwrite.
    let r = t.apply_drafts(vec![(lang, draft)], 2.0);
    assert!(
        r.is_err(),
        "a draft applied over a file that changed under it must be refused or listed, never a silent overwrite (got {r:?})"
    );
}

// ---- wWFMjR: nothing to reveal an error from ---------------------------------------------------

/// A workbench that does not build still lists every file's findings with their file and line,
/// so there is always something for a tool to reveal an error from.
#[test]
fn an_unbuilt_workbench_lists_findings_with_file_and_line_to_reveal_from() {
    let mut s = Session::new().with_remote_runs();
    s.init();
    let broken = Open {
        packages: vec![crate::honest::honest(PackageDoc {
            label: "lang".into(),
            files: vec![
                doc(
                    "wb-package.json",
                    &format!(
                        "{{\"name\": \"lang\", \"version\": \"0.1.0\", \"modules\": [\"lang.bench\", \"other.bench\"], \"files\": {{\"lang.bench\": \"{HASH}\", \"other.bench\": \"{HASH}\"}}}}"
                    ),
                ),
                doc("lang.bench", "bench 1\nlet pi = 3\n"),
                doc("other.bench", "bench 1\nlet = \n"),
            ],
        })],
        ..open()
    };
    s.load_texts(broken, 0.0);
    let list = s.diagnostics();
    assert!(!list.is_empty(), "the unbuilt file's finding is listed");
    assert!(
        list.iter().all(|d| d.file.is_some() && d.line.is_some()),
        "every finding names its file and line: {list:?}"
    );
    assert!(
        list.iter().any(|d| d.file.as_deref() == Some("other.bench")),
        "the broken file is named, so a tool has a place to reveal from: {list:?}"
    );
}

/// RED PROBE. A refused edit answers a `Refused` to its caller and lists nothing in the
/// Diagnostics, so when the page's own words do not reach the person there is no finding to
/// reveal the refusal from (wWFMjR; the shell-floor design, leaf 1TmpOf, must rule).
#[test]
#[ignore = "red probe for h3qCQx: a refused edit lists nothing in Diagnostics, so there is no finding to reveal the refusal from (wWFMjR awaits the shell-floor design)"]
fn red_probe_a_refused_apply_lists_something_to_reveal_from() {
    let mut s = Session::new().with_remote_runs();
    s.init();
    s.load_texts(open(), 0.0);
    let at = index(s.texts(), "wb-package.json");
    s.show_text(at, 1.0).unwrap();
    s.replace_text(&units("junk edit\n"), 0, 2.0);
    let listed = s
        .diagnostics()
        .iter()
        .any(|d| d.file.as_deref() == Some("wb-package.json") && !d.message.is_empty());
    assert!(
        listed,
        "THE RULE: a refusal is said in words the person sees, at a place a tool can reveal from"
    );
}

// ---- LsnVKB: an Apply says ok when a rebuilt record cannot be put in force ----------------------

/// A text the run cannot put in force is never a bare ok: an edit that changes the page tree
/// restarts the run and says so in the report, and one a part cannot build keeps the run with the
/// findings listed. Either way the report says why, and the run in force holds the text it claims.
#[test]
fn an_apply_the_run_cannot_put_in_force_is_listed_not_ok() {
    const CAMERA: &str = include_str!("../../../bench-check/tests/fixtures/workbench/camera/camera.bench");
    const LENSBENCH: &str =
        include_str!("../../../../scripts/bench-wb-dogfood/kits/camera/packages/lensbench/lensbench.bench");
    const SCENE: &str = include_str!("../../../../scripts/bench-wb-dogfood/kits/camera/packages/scene/scene.bench");
    let job = |n: u32, text: &str| RunJob {
        job: n,
        name: "camera.bench".into(),
        text: text.into(),
        step: n,
        kind: job_kind::TEXT,
        files: vec![
            RunFile {
                pkg: 0,
                path: "lensbench/lensbench.bench".into(),
                text: LENSBENCH.into(),
            },
            RunFile {
                pkg: 0,
                path: "scene/scene.bench".into(),
                text: SCENE.into(),
            },
        ],
        ..RunJob::default()
    };
    let mut s = SessionRun::new();
    s.take(&job(1, CAMERA), None);
    // an edit that changes the page tree: the composed run cannot take it in place
    let edited = CAMERA.replace("    (1, .controls),", "    (1, .controls),\n      (1, .text),");
    assert_ne!(edited, CAMERA, "the probe edits the tree");
    let a = s.take(&job(2, &edited), None);
    assert!(
        matches!(a.taken, Taken::Restarted),
        "a tree change takes a new run, not a silent in-place: {:?}",
        a.taken
    );
    assert!(
        a.report.diags.iter().any(|d| d.message.contains("restarted")),
        "the restart is said in the report: {:?}",
        a.report.diags
    );
    assert_eq!(
        s.bench().expect("the new run").in_force(),
        edited,
        "the run in force holds the new text, not defaults on the old record"
    );
    // an edit a part cannot build: the run keeps its text and the report lists the findings
    let broken = CAMERA.replace(".part(stage)", ".part(nothing)");
    let a = s.take(&job(3, &broken), None);
    assert_eq!(a.taken, Taken::Kept, "{:?}", a.taken);
    assert!(
        !a.report.diags.is_empty(),
        "the refusal is listed, never a bare ok: {:?}",
        a.report.diags
    );
}
