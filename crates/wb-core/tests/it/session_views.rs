//! Every view the Program declares is a pane of the dock: the run worker's report names them, the dock opens the new,
//! keeps the old and drops the gone, and the arrangement is kept under a key of the workbench's own.

use wb_abi::schema::store_status;
use wb_abi::{Frame, Patch, Request, RunJob, RunReport};
use wb_core::Session;
use wb_core::page;

const DOC: &str = "bench 1\nfn one() -> int { return 1 }\n";

fn units(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn opened(name: &str) -> (Session, f64) {
    let mut s = Session::new().with_remote_runs();
    s.init();
    s.load(name, &units(DOC), 0.0);
    (s, 0.0)
}

/// Settles the text and answers its run with a report that names `views`.
fn report(s: &mut Session, now: &mut f64, views: Option<&[&str]>) -> Frame {
    // an edit makes a new settle and so a new job
    let at = s.text_units().len();
    s.edit(at, at, &units("\n"), *now).expect("an edit");
    *now += 300.0;
    let f = s.tick(*now).expect("due");
    let job = f
        .requests
        .iter()
        .find_map(|r| match r {
            Request::Run { bytes, .. } => Some(RunJob::decode(bytes).expect("a job")),
            _ => None,
        })
        .expect("a run request");
    let r = RunReport {
        job: job.job,
        views: views.map(|v| v.iter().map(|n| (*n).to_owned()).collect()),
        ..RunReport::default()
    };
    s.apply_report(&r.encode()).expect("a report").expect("current")
}

/// Settles the text and answers its run with a report that names `views`, each with its tab title.
fn report_titled(s: &mut Session, now: &mut f64, views: &[(&str, &str)]) -> Frame {
    let at = s.text_units().len();
    s.edit(at, at, &units("\n"), *now).expect("an edit");
    *now += 300.0;
    let f = s.tick(*now).expect("due");
    let job = f
        .requests
        .iter()
        .find_map(|r| match r {
            Request::Run { bytes, .. } => Some(RunJob::decode(bytes).expect("a job")),
            _ => None,
        })
        .expect("a run request");
    let r = RunReport {
        job: job.job,
        views: Some(views.iter().map(|(n, _)| (*n).to_owned()).collect()),
        view_titles: views.iter().map(|(_, t)| (*t).to_owned()).collect(),
        ..RunReport::default()
    };
    s.apply_report(&r.encode()).expect("a report").expect("current")
}

fn titles(s: &Session) -> Vec<String> {
    s.dock().panes().iter().map(|p| p.title.clone()).collect()
}

fn pane_of(s: &Session, title: &str) -> wb_core::chrome::dock::Pane {
    s.dock()
        .panes()
        .iter()
        .find(|p| p.title == title)
        .unwrap_or_else(|| panic!("no pane {title}: {:?}", titles(s)))
        .clone()
}

fn moves(f: &Frame) -> Vec<(u32, u32)> {
    f.patches
        .iter()
        .filter_map(|p| match p {
            Patch::Move { id, parent, .. } => Some((*id, *parent)),
            _ => None,
        })
        .collect()
}

#[test]
fn the_views_the_report_names_are_panes_titled_by_their_names_and_the_views_pane_is_gone() {
    let (mut s, mut now) = opened("lens.bench");
    assert!(!titles(&s).contains(&"Views".to_owned()));
    let f = report(&mut s, &mut now, Some(&["cross-section", "spot", "prescription"]));
    for name in ["cross-section", "spot", "prescription"] {
        let p = pane_of(&s, name);
        assert!(
            s.dock().layout().open_views().contains(&p.id),
            "{name} is open in the dock"
        );
        let at = moves(&f).into_iter().find(|(id, _)| *id == p.host);
        assert!(
            at.is_some_and(|(_, parent)| parent != page::STASH),
            "{name}'s host is placed in a body: {:?}",
            moves(&f)
        );
    }
    let hosts: std::collections::BTreeSet<u32> = ["cross-section", "spot", "prescription"]
        .iter()
        .map(|n| pane_of(&s, n).host)
        .collect();
    assert_eq!(hosts.len(), 3, "each view has a host of its own");
    let ids: std::collections::BTreeSet<u32> = ["cross-section", "spot", "prescription"]
        .iter()
        .map(|n| pane_of(&s, n).id)
        .collect();
    assert_eq!(ids.len(), 3, "and a pane id of its own");
}

#[test]
fn a_view_the_report_titles_shows_that_title_and_keeps_its_name_as_the_tip() {
    let (mut s, mut now) = opened("lens.bench");
    report_titled(
        &mut s,
        &mut now,
        &[("stage.view.floor", "Floor"), (".controls", "Controls")],
    );
    let floor = pane_of(&s, "Floor");
    assert_eq!(floor.tip, "stage.view.floor");
    assert_eq!(pane_of(&s, "Controls").tip, ".controls");
    assert!(!titles(&s).contains(&"stage.view.floor".to_owned()));
    // the fixed panes have no tip
    assert_eq!(pane_of(&s, "Editor").tip, "");
}

#[test]
fn a_view_with_no_title_in_the_report_shows_its_name() {
    let (mut s, mut now) = opened("lens.bench");
    report(&mut s, &mut now, Some(&["spot"]));
    assert_eq!(pane_of(&s, "spot").tip, "");
}

#[test]
fn the_views_open_beside_the_editor_not_as_its_tabs() {
    let (mut s, mut now) = opened("lens.bench");
    report(&mut s, &mut now, Some(&["cross-section", "spot"]));
    let editor_tile = s.dock().layout().tile_of(page::PANE_EDITOR).expect("editor").id;
    for name in ["cross-section", "spot"] {
        let p = pane_of(&s, name);
        let tile = s.dock().layout().tile_of(p.id).expect("open").id;
        assert_ne!(tile, editor_tile, "{name} is beside the editor");
    }
}

#[test]
fn a_view_that_leaves_the_text_drops_its_pane_one_that_stays_keeps_its_place_and_a_new_one_opens() {
    let (mut s, mut now) = opened("lens.bench");
    report(&mut s, &mut now, Some(&["a", "b"]));
    let (a, b) = (pane_of(&s, "a"), pane_of(&s, "b"));
    let a_tile = s.dock().layout().tile_of(a.id).expect("open").id;
    report(&mut s, &mut now, Some(&["a", "c"]));
    assert!(titles(&s).contains(&"a".to_owned()) && titles(&s).contains(&"c".to_owned()));
    assert!(!titles(&s).contains(&"b".to_owned()), "b is dropped");
    assert!(s.dock().layout().tile_of(b.id).is_none(), "and gone from the layout");
    assert_eq!(pane_of(&s, "a").id, a.id, "a keeps its id");
    assert_eq!(s.dock().layout().tile_of(a.id).expect("kept").id, a_tile);
    let c = pane_of(&s, "c");
    assert!(s.dock().layout().open_views().contains(&c.id), "c opens");
    // a rename is a drop and an open
    report(&mut s, &mut now, Some(&["a", "d"]));
    assert!(!titles(&s).contains(&"c".to_owned()) && titles(&s).contains(&"d".to_owned()));
}

#[test]
fn a_report_that_did_not_look_leaves_the_panes_and_an_empty_list_removes_them() {
    let (mut s, mut now) = opened("lens.bench");
    report(&mut s, &mut now, Some(&["a"]));
    report(&mut s, &mut now, None);
    assert!(
        titles(&s).contains(&"a".to_owned()),
        "a text that does not check keeps its panes"
    );
    report(&mut s, &mut now, Some(&[]));
    assert!(!titles(&s).contains(&"a".to_owned()));
}

#[test]
fn a_closed_view_pane_stays_closed_while_the_view_stays() {
    let (mut s, mut now) = opened("lens.bench");
    report(&mut s, &mut now, Some(&["a", "b"]));
    let a = pane_of(&s, "a");
    let known: Vec<u32> = s.dock().panes().iter().map(|p| p.id).collect();
    let closed = s.dock().layout().close_view(a.id, &known);
    let saved = closed.serialize();
    // the page answers the storage read with an arrangement in which a is closed
    let key_tag = s.dock().pending_read().expect("a read is out");
    s.stored(key_tag, store_status::FOUND, saved.as_bytes(), now)
        .expect("a frame");
    report(&mut s, &mut now, Some(&["a", "b"]));
    assert!(!s.dock().layout().open_views().contains(&a.id), "a stays closed");
    assert!(
        s.dock().panes().iter().any(|p| p.id == a.id),
        "but is still a pane to open from the menu"
    );
}

fn gets(f: &Frame) -> Vec<String> {
    f.requests
        .iter()
        .filter_map(|r| match r {
            Request::StorageGet { key, .. } => Some(key.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn the_arrangement_is_kept_under_a_key_that_names_the_programs_file() {
    let mut s = Session::new().with_remote_runs();
    s.init();
    let f = s.load("lens.bench", &units(DOC), 0.0);
    let lens = gets(&f);
    assert_eq!(lens.len(), 1, "{lens:?}");
    assert!(
        lens[0].starts_with(page::DOCK_KEY) && lens[0].contains("lens.bench"),
        "{lens:?}"
    );
    let f = s.load("synth.bench", &units(DOC), 0.0);
    let synth = gets(&f);
    assert_eq!(synth.len(), 1);
    assert_ne!(synth, lens, "another file, another arrangement");
    let f = s.load("synth.bench", &units(DOC), 0.0);
    assert!(gets(&f).is_empty(), "the same file again does not ask again");
}

#[test]
fn a_saved_arrangement_that_places_views_applies_when_the_views_arrive_after_the_answer() {
    let (mut s, mut now) = opened("lens.bench");
    report(&mut s, &mut now, Some(&["a", "b"]));
    let (a, b) = (pane_of(&s, "a"), pane_of(&s, "b"));
    let known: Vec<u32> = s.dock().panes().iter().map(|p| p.id).collect();
    // stack b above the editor, as a person might have
    let editor_tile = s.dock().layout().tile_of(page::PANE_EDITOR).expect("editor").id;
    let arranged = s
        .dock()
        .layout()
        .split_with(b.id, editor_tile, wb_core::chrome::dock_model::Side::Top, &known);
    let saved = arranged.serialize();

    // a new visit: the file loads, the answer comes first, the views second
    let mut t = Session::new().with_remote_runs();
    t.init();
    t.load("lens.bench", &units(DOC), 0.0);
    let tag = t.dock().pending_read().expect("a read is out");
    t.stored(tag, store_status::FOUND, saved.as_bytes(), 0.0);
    let mut now = 0.0;
    report(&mut t, &mut now, Some(&["a", "b"]));
    let (a2, b2) = (pane_of(&t, "a"), pane_of(&t, "b"));
    assert_eq!(
        (a2.id, b2.id),
        (a.id, b.id),
        "ids are the views' own, the same on every visit"
    );
    let kept = t.dock().layout().tile_of(b2.id).expect("open");
    let editor = t.dock().layout().tile_of(page::PANE_EDITOR).expect("editor");
    assert_ne!(kept.id, editor.id);
    assert_eq!(
        t.dock().layout().serialize(),
        arranged.serialize(),
        "the saved arrangement, views and all"
    );
}

#[test]
fn a_call_that_knows_no_clock_keeps_the_settle_timer_short() {
    // rev62a: `stored` and the other exports with no time of their own pass 0.0, which made a pending settle's timer
    // `due - 0` and so a second long; the session remembers the last time it was given.
    let mut s = Session::new().with_remote_runs();
    s.init();
    s.load("a.bench", &units(DOC), 100_000.0);
    let tag = s.dock().pending_read().expect("a read is out");
    let saved = br#"{"v":1,"root":null,"closed":[1,3,4]}"#;
    let f = s
        .stored(tag, store_status::FOUND, saved, 0.0)
        .expect("the arrangement changes");
    let ms = f.requests.iter().find_map(|r| match r {
        Request::Timer { ms } => Some(*ms),
        _ => None,
    });
    assert!(
        ms.is_some_and(|m| m <= 260),
        "the timer is the settle's own 250 ms, not {ms:?}"
    );
}

/// Answers the settle with a report that names `views` and carries `page`.
fn report_page(s: &mut Session, now: &mut f64, views: &[&str], page: wb_abi::PageCell) {
    let at = s.text_units().len();
    s.edit(at, at, &units("\n"), *now).expect("an edit");
    *now += 300.0;
    let f = s.tick(*now).expect("due");
    let job = f
        .requests
        .iter()
        .find_map(|r| match r {
            Request::Run { bytes, .. } => Some(RunJob::decode(bytes).expect("a job")),
            _ => None,
        })
        .expect("a run request");
    let r = RunReport {
        job: job.job,
        views: Some(views.iter().map(|n| (*n).to_owned()).collect()),
        page: Some(page),
        ..RunReport::default()
    };
    s.apply_report(&r.encode()).expect("a report").expect("current");
}

#[test]
fn a_workbench_files_page_tree_is_the_default_arrangement_of_its_panes() {
    use wb_abi::PageCell;
    let (mut s, mut now) = opened("survey.bench");
    let tree = PageCell::Row(vec![
        (1_000, PageCell::Pane("ground".into())),
        (1_000, PageCell::Pane(".controls".into())),
        (1_000, PageCell::Pane("log".into())),
    ]);
    report_page(&mut s, &mut now, &["ground", ".controls", "log"], tree.clone());
    let ids: Vec<(u32, String)> = ["ground", ".controls", "log"]
        .iter()
        .map(|n| (pane_of(&s, n).id, (*n).to_owned()))
        .collect();
    let want = page::workbench_layout(&tree, &ids);
    let got: Vec<Vec<u32>> = s.dock().layout().tiles().iter().map(|t| t.views.clone()).collect();
    // the page has no `sample` here, so the Ask pane the tree would place is not one of its panes
    let want: Vec<Vec<u32>> = want
        .tiles()
        .iter()
        .map(|t| t.views.iter().copied().filter(|&p| p != page::PANE_ASK).collect())
        .collect();
    assert_eq!(got, want);
}
