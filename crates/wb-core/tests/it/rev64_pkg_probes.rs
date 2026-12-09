//! Review probes for the packages and actions half of 21b10edc (rev64-pkg).

use crate::live_actions::lens_with_actions;
use wb_abi::schema::event;
use wb_abi::{Frame, Request};
use wb_core::Session;
use wb_core::actions::{Edit, Gives, Step};
use wb_core::live::{Commit, Live};
use wb_core::texts::{Doc, Open, PackageDoc};

fn splice(text: &str, c: &Commit) -> String {
    let mut u: Vec<u16> = text.encode_utf16().collect();
    u.splice(c.start as usize..(c.start + c.del) as usize, c.text.iter().copied());
    String::from_utf16(&u).unwrap()
}

/// The Program's own prefix for the address of surface 0's radius, as an action gives it.
fn head(text: &str) -> String {
    let mut l = Live::open("lens.bench", text).unwrap().unwrap();
    let w = l.action_slice("tidy", None).unwrap().1.unwrap();
    let (Step::Finished(Gives::Edits(e)), _) = l.action_slice("tidy", Some(w)).unwrap() else {
        panic!()
    };
    e[0].target.strip_suffix("surface[0].radius").unwrap().to_owned()
}

fn edit(target: String, value: &str) -> Edit {
    Edit {
        target,
        value: value.into(),
    }
}

#[test]
fn non_ascii_before_the_edits_and_edits_out_of_order_land() {
    let text = lens_with_actions().replacen("bench 1\n", "bench 1\n// \u{1F600}\u{e9}\u{4e2d}\n", 1);
    let h = head(&text);
    let mut l = Live::open("lens.bench", &text).unwrap().unwrap();
    let edits = vec![
        edit(format!("{h}surface[1].radius"), "70.5"),
        edit(format!("{h}surface[0].radius"), "60.0"),
    ];
    let c = l.action_commit(&edits).expect("a valid set lands");
    let out = splice(&text, &c);
    assert!(out.contains("60.0") && out.contains("70.5"), "both landed");
    assert_eq!(wb_abi::text_hash(text.encode_utf16()), c.base_hash);
    assert!(out.starts_with("bench 1\n// \u{1F600}\u{e9}\u{4e2d}\n"));
    // exactly two literals changed: same length class, same lines
    assert_eq!(out.lines().count(), text.lines().count());
}

#[test]
fn an_edit_that_changes_nothing_is_not_a_refusal() {
    let text = lens_with_actions();
    let h = head(&text);
    let mut l = Live::open("lens.bench", &text).unwrap().unwrap();
    // 61.5 is surface 0's radius (the csv says so)
    let c = l
        .action_commit(&[edit(format!("{h}surface[0].radius"), "61.5")])
        .expect("same value");
    assert_eq!(splice(&text, &c), text);
}

fn doc(path: &str, text: &str) -> Doc {
    Doc {
        path: path.into(),
        bytes: text.as_bytes().to_vec(),
    }
}

fn downloads(f: &Frame) -> Vec<String> {
    f.requests
        .iter()
        .filter_map(|r| match r {
            Request::Download { name, .. } => Some(name.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn download_name_has_no_path_from_a_label() {
    let mut s = Session::new().with_remote_runs();
    s.init();
    s.load_texts(
        Open {
            book: Vec::new(),
            program: Some(("main.bench".into(), "bench 1\n".into())),
            packages: vec![PackageDoc {
                label: "../evil".into(),
                files: vec![doc("wb-package.json", "{}"), doc("a.bench", "bench 1\n")],
            }],
        },
        0.0,
    );
    let id = s.pane_node("file").unwrap();
    s.event(id, event::CHANGE, 2, 0.0);
    let b = s.pane_node("download_package").unwrap();
    let f = s.event(b, event::CLICK, 0, 0.0);
    let names = downloads(&f);
    assert_eq!(names.len(), 1, "{:?}", f.requests);
    for n in names {
        assert!(!n.contains('/') && !n.contains('\\'), "name escapes: {n}");
    }
}

#[test]
fn a_preset_of_the_second_package_with_a_shared_label_opens_that_package() {
    let pk = |tag: &str| PackageDoc {
        label: "lang".into(),
        files: vec![
            doc("wb-package.json", "{}"),
            doc("ex.bench", &format!("bench 1\n// {tag}\n")),
        ],
    };
    let opened = || {
        let mut s = Session::new().with_remote_runs();
        s.init();
        s.load_texts(
            Open {
                book: Vec::new(),
                program: Some(("main.bench".into(), "bench 1\n".into())),
                packages: vec![pk("FIRST"), pk("SECOND")],
            },
            0.0,
        );
        s
    };
    // the picker numbers them `lang` and `lang (2)`; the Open request names a package by its number
    let f = opened().open_file("lang", 2, "ex.bench", 1.0).unwrap();
    let t = String::from_utf16_lossy(&f.window.text);
    assert!(
        t.contains("SECOND") && !t.contains("FIRST"),
        "the second package opens: {t}"
    );
    let f = opened().open_file("lang", 1, "ex.bench", 1.0).unwrap();
    let t = String::from_utf16_lossy(&f.window.text);
    assert!(t.contains("FIRST") && !t.contains("SECOND"), "{t}");
    assert!(
        opened().open_file("other", 2, "ex.bench", 1.0).is_none(),
        "the label must match the number"
    );
}

// ---- an action's edits and a timeline move ----

mod timeline_move {
    use wb_abi::schema::event;
    use wb_abi::{Event, Frame, Request, RunJob};
    use wb_core::Session;
    use wb_core::session_run::{SessionRun, Taken};

    const SYNTH: &str = include_str!("../../../../web/test/fixtures/synth.bench");

    fn text() -> String {
        let t = SYNTH.replacen(
            "{ Node, View, el, text }",
            "{ Gives, Step, edit, Node, View, el, text }",
            1,
        );
        let t = t
            .replacen(
                "pub builder Synth",
                "record Tuning { done: int = 0 }\npub builder Synth",
                1,
            )
            .replacen("Synth()\n", "Synth().ratio(2.0)\n", 1);
        t.replacen(
            "pub ui Synth {\n",
            "pub ui Synth {\n  /// Tune\n  action tune(st: State, p: Synth, w: inout Tuning) -> Step {\n    w.done += 1\n    if w.done < 2 { return .more(progress: 0.5) }\n    return .finished(gives: .edits(changes: [edit(p.ratio, 5.0)]))\n  }\n",
            1,
        )
    }

    fn units(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }

    fn job_of(f: &Frame) -> Option<RunJob> {
        f.requests.iter().find_map(|r| match r {
            Request::Run { bytes, .. } => Some(RunJob::decode(bytes).expect("a job")),
            _ => None,
        })
    }

    fn press(node: u32) -> Event {
        Event {
            node,
            target: node,
            kind: event::ACTIVATE,
            mods: 0,
            pointer: 0,
            x: 0.0,
            y: 0.0,
            box_w: 0.0,
            box_h: 0.0,
            value: String::new(),
            under: Vec::new(),
        }
    }

    #[test]
    fn an_action_begun_before_a_timeline_scrub_does_not_land_its_edits_on_the_moved_text() {
        let mut s = Session::new().with_remote_runs();
        s.init();
        s.load("synth.bench", &units(&text()), 0.0);
        let mut r = SessionRun::new();
        let mut now = 0.0;
        let settle = |s: &mut Session, r: &mut SessionRun, now: &mut f64| {
            *now += 300.0;
            let job = job_of(&s.tick(*now).expect("a job frame")).expect("job");
            let a = r.take(&job, None);
            s.apply_report(&a.report.encode()).expect("report");
            if let Some((st, mv)) = r.take_step() {
                s.at_step(st, mv, *now);
            }
            a.taken
        };
        assert_eq!(settle(&mut s, &mut r, &mut now), Taken::Opened);
        r.show(0);
        r.pane_patches();
        for i in 0..60 {
            r.frame(1000.0 + i as f64 * 16.0);
        }
        now += 2000.0;
        let t = String::from_utf16(&s.text_units()).unwrap();
        let at = t.find("ratio(2.0)").unwrap();
        s.edit(at, at + "ratio(2.0)".len(), &units("ratio(3.0)"), now).unwrap();
        assert_eq!(settle(&mut s, &mut r, &mut now), Taken::InPlace);
        for i in 0..60 {
            r.frame(3000.0 + i as f64 * 16.0);
        }
        r.pane_patches();
        // press the action and run its first slice
        let node = r
            .action_node(0, false)
            .unwrap_or_else(|| panic!("{}", r.package_markup()));
        r.pane_event(&press(node));
        r.continue_work();
        assert!(r.has_more(), "sliced, one more slice: {}", r.package_markup());
        // the person scrubs to before the edit: the text in force is another text
        r.seek(0.25);
        if let Some((st, mv)) = r.take_step() {
            s.at_step(st, mv, now);
        }
        assert!(String::from_utf16(&s.text_units()).unwrap().contains("ratio(2.0)"));
        r.continue_work();
        r.pane_patches();
        assert!(
            r.take_action_commits().pop().is_none(),
            "the text moved under the action; its edits must not land"
        );
    }
}
