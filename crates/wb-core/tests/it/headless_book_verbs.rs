//! The book's verbs on the headless page (leaf Fl5SWS): `open`, `set`, `control`, `action`, `show`, `reveal`, `edit`,
//! `play`, `book` and `ask`, each done as the page does it. A fixture Program of its own has a param, a `to:` slider,
//! a choice, buttons, triggers and an action; Lens Bench is the workbench file, and its Quick Start is run as a script.

use std::path::{Path, PathBuf};
use wb_core::headless::{Batch, Page, Row, Status, batch_text};
use wb_core::texts::{Doc, Open, PackageDoc};

fn examples() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples")
}

/// Every file under a package folder, by its path from the folder.
fn collect(root: &Path, dir: &Path, out: &mut Vec<Doc>) {
    for e in std::fs::read_dir(dir).expect("a folder").flatten() {
        let path = e.path();
        if path.is_dir() {
            collect(root, &path, out);
        } else {
            out.push(Doc {
                path: path.strip_prefix(root).unwrap().to_string_lossy().into_owned(),
                bytes: std::fs::read(&path).expect("a file"),
            });
        }
    }
}

/// An example's entry and every file of each package beside it, as a bundled page carries them.
fn example(dir: &str, entry: &str) -> Open {
    let root = examples().join(dir);
    let text = std::fs::read_to_string(root.join(entry)).expect("the entry");
    let mut packages = Vec::new();
    let mut labels: Vec<_> = std::fs::read_dir(root.join("packages"))
        .expect("packages")
        .map(|e| e.expect("entry").path())
        .collect();
    labels.sort();
    for p in labels {
        let mut files = Vec::new();
        collect(&p, &p, &mut files);
        files.sort_by(|a, b| a.path.cmp(&b.path));
        packages.push(PackageDoc {
            label: p.file_name().unwrap().to_string_lossy().into_owned(),
            files,
        });
    }
    Open {
        book: Vec::new(),
        program: Some((entry.to_owned(), text)),
        packages,
    }
}

fn dev() -> Page {
    let text = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/it/headless_verbs.bench"))
        .expect("the fixture");
    Page::open(Open {
        book: Vec::new(),
        program: Some(("dev.bench".into(), text)),
        packages: Vec::new(),
    })
}

fn lens() -> Page {
    Page::open(example("lens-bench", "lens-bench.bench"))
}

/// The hook text the last `print` of `part` made.
fn last_text(b: &Batch) -> String {
    b.blocks
        .iter()
        .flat_map(|bl| bl.rows.iter())
        .filter_map(|r| match r {
            Row::Text { line, .. } => Some(line.clone()),
            _ => None,
        })
        .next_back()
        .expect("a text row")
}

/// The number after `v = ` in a hook text.
fn v_of(text: &str) -> f64 {
    text.strip_prefix("v = ")
        .and_then(|t| t.split(' ').next())
        .and_then(|n| n.parse().ok())
        .unwrap_or_else(|| panic!("no v in {text}"))
}

fn edits(b: &Batch) -> Vec<(String, usize, String, String)> {
    b.blocks
        .iter()
        .flat_map(|bl| bl.rows.iter())
        .filter_map(|r| match r {
            Row::Edit { file, line, old, new } => Some((file.clone(), *line, old.clone(), new.clone())),
            _ => None,
        })
        .collect()
}

fn ok(b: &Batch) {
    assert!(!b.failed(), "{}", batch_text(b));
}

fn depths(p: &Page) -> (usize, usize) {
    p.session().texts().history().depths()
}

#[test]
fn a_literal_set_at_t_moves_the_outputs_and_prints_an_edit_row() {
    // the Program's only inputs are its sliders (a param and a `to:` Control): no event reaches the run but an edit
    let mut page = dev();
    let b = page.run_script("@2 print\nset path=dev.rate value=3\nprint\n@3 print\n");
    ok(&b);
    let t: Vec<f64> = b
        .blocks
        .iter()
        .flat_map(|bl| bl.rows.iter())
        .filter_map(|r| match r {
            Row::Text { line, .. } => Some(v_of(line)),
            _ => None,
        })
        .collect();
    // the edit is at T = 2 and takes the run in place: the state at the edit is unchanged, and a second later the
    // outputs moved by the new rate (3) a tick for ten ticks, not the old (1)
    assert_eq!(t[0], t[1], "{t:?}");
    assert!((t[2] - t[1] - 30.0).abs() < 3.1, "{t:?}\n{}", batch_text(&b));
    assert_eq!(
        edits(&b),
        [(
            "dev.bench".to_owned(),
            26,
            "pub let dev = Dev().rate(1.0).shape(.disc)".to_owned(),
            "pub let dev = Dev().rate(3.0).shape(.disc)".to_owned()
        )],
        "{}",
        batch_text(&b)
    );
    assert!(batch_text(&b).contains("edit dev.bench:26"), "{}", batch_text(&b));
}

#[test]
fn set_param_is_a_slider_release_and_one_undo_step() {
    let mut page = dev();
    let before = depths(&page);
    let b = page.run_script("set param=gain value=2\nwait for=1\nprint\n");
    ok(&b);
    assert_eq!(depths(&page).0, before.0 + 1, "one undo step");
    assert_eq!(
        edits(&b),
        [(
            "dev.bench".to_owned(),
            25,
            "let gain = param(1.0, in: 0.0...2.0)".to_owned(),
            "let gain = param(2.0, in: 0.0...2.0)".to_owned()
        )],
        "{}",
        batch_text(&b)
    );
    // v steps by rate * gain = 2 a tick
    assert!(v_of(&last_text(&b)) >= 20.0, "{}", batch_text(&b));
}

#[test]
fn set_refuses_what_the_resolver_refuses_and_changes_nothing() {
    let mut page = dev();
    let before = depths(&page);
    for (line, code, tip) in [
        ("set param=gian value=1", "M002", "did you mean `gain`?"),
        ("set path=nothing.rate value=1", "M002", ""),
        ("set path=dev.rate value=99", "M003", ""),
        ("set path=dev.rate value=.disc", "M003", ""),
    ] {
        let b = page.run_script(line);
        match &b.blocks[0].status {
            Status::Error { code: c, tip: t, .. } => {
                assert_eq!(c, code, "{line}: {}", batch_text(&b));
                assert!(t.contains(tip), "{line}: {t}");
            }
            s => panic!("{line}: {s:?}"),
        }
    }
    assert_eq!(depths(&page), before, "nothing was written");
}

#[test]
fn control_plays_a_number_a_choice_buttons_and_triggers_through_the_form() {
    let mut page = dev();
    let b = page.run_script(
        "control name=rate value=4\n\
         control name=shape value=.cone\n\
         control name=pads press=fire\n\
         control name=notes index=1 hold=0.5\n\
         wait for=1\nprint\n",
    );
    ok(&b);
    let text = last_text(&b);
    assert!(text.contains("rate 4.0"), "{text}");
    assert!(text.contains("fire true") || text.contains("fire false"), "{text}");
    // the choice and the slider each wrote their literal: two edit rows
    let e = edits(&b);
    assert_eq!(e.len(), 2, "{e:?}");
    assert!(e[0].3.contains("rate(4.0)"), "{e:?}");
    assert!(e[1].3.contains("shape(.cone)"), "{e:?}");
    // the trigger went down and up: held is back to 0
    assert!(text.contains("held 0"), "{text}");
}

#[test]
fn control_refuses_a_form_the_kind_does_not_take() {
    let mut page = dev();
    for (line, code) in [
        ("control name=rate press=go", "M003"),
        ("control name=pads value=1", "M003"),
        ("control name=rat value=1", "M002"),
        ("control name=rate value=99", "M003"),
    ] {
        let b = page.run_script(line);
        assert!(
            matches!(&b.blocks[0].status, Status::Error { code: c, .. } if c == code),
            "{line}: {}",
            batch_text(&b)
        );
    }
}

#[test]
fn an_action_runs_as_its_button_does_and_its_edits_land_as_one_step() {
    let mut page = dev();
    let before = depths(&page);
    let b = page.run_script("action name=rateFive\nwait for=0.5\nprint\n");
    ok(&b);
    assert_eq!(depths(&page).0, before.0 + 1);
    assert!(edits(&b)[0].3.contains("rate(5.0)"), "{}", batch_text(&b));
    let b = page.run_script("action name=rateFiv");
    assert!(
        matches!(&b.blocks[0].status, Status::Error { code, tip, .. } if code == "M002" && tip.contains("rateFive")),
        "{}",
        batch_text(&b)
    );
}

/// 1D2ZxG: `action name=` was reported to say ok and do nothing. The edits action above proves one half;
/// this proves the file half: a `.text` action's file reaches the writer `wb run --out` gives, by its name.
#[test]
fn a_text_actions_file_is_written_through_the_writers() {
    let written = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let sink = written.clone();
    let mut page = dev().with_writer(move |name, bytes| {
        sink.borrow_mut().push((name.to_owned(), bytes.to_vec()));
        Ok(())
    });
    let b = page.run_script("action name=saveRate\n");
    ok(&b);
    let files = written.borrow();
    assert_eq!(files.len(), 1, "the action's file was not written: {}", batch_text(&b));
    assert_eq!(files[0].0, "rate.txt");
    assert_eq!(String::from_utf8_lossy(&files[0].1), "1", "the file holds the rate");
    // without a writer the file is kept for `expect saved=`, as a step's `Save` is
    let mut page = dev();
    let b = page.run_script("action name=saveRate\nexpect saved=rate.txt has=1\n");
    ok(&b);
}

#[test]
fn edit_is_one_undoable_text_edit_and_a_text_that_does_not_check_fails_with_its_findings() {
    let mut page = dev();
    let before = depths(&page);
    let b = page.run_script(
        "edit file=dev.bench find=\"rate(1.0).shape(.disc)\" with=\"rate(2.0).shape(.disc)\"\nwait for=1\nprint\n",
    );
    ok(&b);
    assert_eq!(depths(&page).0, before.0 + 1);
    assert!(last_text(&b).contains("rate 2.0"), "{}", batch_text(&b));
    let after = depths(&page);
    let b = page.run_script("edit file=dev.bench find=\"rate(2.0).shape(.disc)\" with=\"rate(\"");
    match &b.blocks[0].status {
        Status::Error { code, message, .. } => {
            assert_eq!(code, "M006");
            assert!(message.contains("does not check"), "{message}");
        }
        s => panic!("{s:?}"),
    }
    assert_eq!(depths(&page), after, "a text that does not check is not written");
    let b = page.run_script("edit file=dev.bench find=\"nothing here\" with=\"x\"");
    assert!(matches!(&b.blocks[0].status, Status::Error { code, .. } if code == "M005"));
}

#[test]
fn reveal_prints_the_selected_lines() {
    let mut page = dev();
    let b = page.run_script("reveal file=dev.bench name=gain\nreveal file=dev.bench find=\"Dev().rate(2.0)\"\n");
    ok(&b);
    let text = batch_text(&b);
    assert!(
        text.contains("pane editor  let gain = param(1.0, in: 0.0...2.0)"),
        "{text}"
    );
    assert!(
        text.contains("pane editor  pub let other = Dev().rate(2.0).shape(.ring)"),
        "{text}"
    );
}

#[test]
fn show_brings_a_pane_to_front_and_names_the_panes_when_it_is_none() {
    let mut page = lens();
    let b = page.run_script("show pane=design.spots\nshow pane=design.mtf\nshow pane=nothing\n");
    assert_eq!(b.blocks[0].status, Status::Ok, "{}", batch_text(&b));
    assert_eq!(b.blocks[1].status, Status::Ok);
    assert!(
        matches!(&b.blocks[2].status, Status::Error { code, .. } if code == "M002"),
        "{}",
        batch_text(&b)
    );
}

#[test]
fn open_takes_a_pub_let_other_than_the_first_a_package_example_and_refuses_a_name_that_is_neither() {
    let mut page = dev();
    ok(&page.run_script("open name=dev"));
    let b = page.run_script("open name=other\nwait for=0.3\nprint\n");
    ok(&b);
    let text = last_text(&b);
    assert!(text.contains("rate 2.0"), "the run is now on `other`: {text}");
    let (listed, open) = page.session().programs();
    assert_eq!(listed, ["dev", "other"], "the Run pane's picker lists both");
    assert_eq!(open, Some("other"));
    // and back: the first is the default, so the choice is cleared
    let b = page.run_script("open name=dev\nwait for=0.3\nprint\n");
    ok(&b);
    assert!(last_text(&b).contains("rate 1.0"), "{}", last_text(&b));
    assert_eq!(page.session().programs().1, Some("dev"));
    let mut page = lens();
    let b = page.run_script("open name=singlet\n");
    ok(&b);
    assert_eq!(
        page.session().texts().shown_path(),
        Some("examples/singlet.bench"),
        "{}",
        batch_text(&b)
    );
    let b = page.run_script("open name=nothing");
    assert!(
        matches!(&b.blocks[0].status, Status::Error { code, .. } if code == "M002"),
        "{}",
        batch_text(&b)
    );
}

#[test]
fn book_prints_the_pages_heading_and_links_and_ask_is_a_note() {
    let mut page = lens().with_book(&book_of("lens-bench"));
    let b = page.run_script("book page=quick-start\nask q=\"why?\"\n");
    assert_eq!(b.blocks[0].status, Status::Ok, "{}", batch_text(&b));
    let text = batch_text(&b);
    assert!(text.contains("pane book  # Quick Start"), "{text}");
    assert!(text.contains("wb:open?name=lensBench"), "{text}");
    assert!(matches!(&b.blocks[1].status, Status::Note(n) if n.contains("not run headless")));
    let b = page.run_script("book page=nothing");
    assert!(matches!(&b.blocks[0].status, Status::Error { code, .. } if code == "M010"));
}

/// The book's files of an example, as (`book/<file>`, text).
fn book_of(dir: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(examples().join(dir).join("book"))
        .expect("a book")
        .flatten()
    {
        let name = e.file_name().to_string_lossy().into_owned();
        out.push((
            format!("book/{name}"),
            std::fs::read_to_string(e.path()).expect("a page"),
        ));
    }
    out.sort();
    out
}

/// The links of a page as script lines: `wb:` targets in reading order, the `(wb:...)` of each Markdown link.
fn links_of(md: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = md;
    while let Some(i) = rest.find("](wb:") {
        let tail = &rest[i + 2..];
        let end = tail.find(')').expect("a closed link");
        out.push(tail[..end].to_owned());
        rest = &tail[end..];
    }
    out
}

#[test]
fn every_link_of_lens_benchs_quick_start_runs_as_a_line_and_succeeds() {
    let book = book_of("lens-bench");
    let quick = &book
        .iter()
        .find(|(p, _)| p == "book/quick-start.md")
        .expect("the quick start")
        .1;
    let lines = links_of(quick);
    assert!(lines.len() >= 8, "{lines:?}");
    let mut page = lens().with_book(&book);
    let b = page.run_script(&lines.join("\n"));
    assert_eq!(b.blocks.len(), lines.len());
    // `ask` is a note, never a failure; every other link is ok
    assert!(!b.failed(), "{}", batch_text(&b));
    assert_eq!(b.counts(), (lines.len(), 0, 0), "{}", batch_text(&b));
    // each link did what it says: the param's literal and the surface's radius were written, as edit rows
    let text = batch_text(&b);
    assert!(
        text.contains("edit lens-bench.bench:") && text.contains("param(8.0,"),
        "{text}"
    );
    assert!(
        text.contains("radius: 83.6,") && text.contains("radius: 70.0,"),
        "{text}"
    );
    // the links did what they say: the surface is now 70 mm and the singlet is open
    assert!(
        page.session()
            .texts()
            .shown_path()
            .is_some_and(|p| p == "examples/singlet.bench"),
        "{:?}",
        page.session().texts().shown_path()
    );
}

#[test]
fn play_plays_a_log_of_the_book_from_the_start() {
    // a run's record is a log with its inputs: a Control's edit of the literal is among them, so a page that plays it
    // lands where the first one was
    let mut first = dev();
    let b = first.run_script("control name=rate value=4\nwait for=1\nprint\nrecord file=r.json\n");
    ok(&b);
    let rec = b
        .blocks
        .iter()
        .flat_map(|bl| bl.rows.iter())
        .find_map(|r| match r {
            Row::File { bytes, .. } => Some(wb_base::parse(&String::from_utf8_lossy(bytes)).expect("a record")),
            _ => None,
        })
        .expect("a record");
    // a Program's record holds its run log
    let log = rec.get("log").cloned().expect("a log");
    let files = [("book/story.json".to_owned(), wb_base::canonical(&log))];
    let mut page = dev().with_book(&files);
    let b = page.run_script("play log=book/story.json\nprint\n");
    ok(&b);
    assert!(last_text(&b).contains("rate 4.0"), "{}", batch_text(&b));
    let b = page.run_script("play log=book/nothing.json");
    assert!(matches!(&b.blocks[0].status, Status::Error { code, .. } if code == "M007"));
}

/// The T values a batch's `Row::At` rows hold.
fn at_of(b: &Batch) -> Vec<f64> {
    b.blocks
        .iter()
        .flat_map(|bl| bl.rows.iter())
        .filter_map(|r| match r {
            Row::At(t) => Some(*t),
            _ => None,
        })
        .collect()
}

/// Records a Program's run log through the page itself: drive it, `record file=`, and hand back the record's inner log.
/// The `wb-run-record` a batch's `record file=` wrote, and the run log inside it.
fn record_log_of(b: &Batch) -> wb_base::Value {
    b.blocks
        .iter()
        .flat_map(|bl| bl.rows.iter())
        .find_map(|r| match r {
            Row::File { bytes, .. } => Some(wb_base::parse(&String::from_utf8_lossy(bytes)).expect("a record")),
            _ => None,
        })
        .and_then(|rec| rec.get("log").cloned())
        .expect("a record with a log")
}

fn page_log_of(page: &mut Page, script: &str) -> wb_base::Value {
    let b = page.run_script(script);
    ok(&b);
    record_log_of(&b)
}

/// A page log plays back on a Program whose packages are files, not built-ins. The recovery replay opens the fresh run on
/// the job's files (`sources_of`): an empty `MemorySources` would fail the check of any Program that `use`s a file package,
/// and the log would play nowhere — the page would stay at T = 0 with none of its inputs applied (the symptom session 100
/// found on the habit tracker, where `play log=` of a native record left the page at T = 0; the cause was never the log's
/// pacing: both page runs are display-paced).
#[test]
fn play_log_applies_a_page_log_on_a_program_with_file_packages() {
    let mut first = Page::open(example("habit-tracker", "habits.bench"));
    let b0 = first.run_script(
        "now at=2026-01-01T12:00:00Z\ncontrol name=draft value=Run\nwait for=1\ncontrol name=add\nwait for=2\nprint\nrecord file=r.json\n",
    );
    ok(&b0);
    assert!(
        batch_text(&b0).contains("1 habits"),
        "the log to play must be one that added a habit: {}",
        batch_text(&b0)
    );
    let log = record_log_of(&b0);
    let files = [("book/story.json".to_owned(), wb_base::canonical(&log))];
    let mut page = Page::open(example("habit-tracker", "habits.bench")).with_book(&files);
    let b = page.run_script("play log=book/story.json\nprint\n");
    ok(&b);
    let ts = at_of(&b);
    assert!(
        ts.first().is_some_and(|t| *t > 0.0),
        "the log's last input is past T = 0, so the run must stand past it: {ts:?}"
    );
    let text = batch_text(&b);
    assert!(text.contains("1 habits"), "the log's add applied: {text}");
}

/// The form that works today keeps working: a Program whose packages are built-ins (dev.bench uses `view`) replays its
/// page log and stands where the log ends.
#[test]
fn play_log_advances_t_on_a_program_with_builtin_packages() {
    let mut first = dev();
    let log = page_log_of(
        &mut first,
        "control name=rate value=4\nwait for=1\nrecord file=r.json\n",
    );
    let files = [("book/story.json".to_owned(), wb_base::canonical(&log))];
    let mut page = dev().with_book(&files);
    let b = page.run_script("play log=book/story.json\nprint\n");
    ok(&b);
    let ts = at_of(&b);
    assert!(
        ts.first().is_some_and(|t| *t > 0.0),
        "a clocked Program's page log advances T: {ts:?}"
    );
    assert!(last_text(&b).contains("rate 4.0"), "{}", batch_text(&b));
}

/// Lens Bench with the `.controls` pane left out of its `.show`: the Controls have no form to play.
fn lens_without_controls() -> Page {
    let mut open = example("lens-bench", "lens-bench.bench");
    let (name, text) = open.program.take().expect("the entry");
    assert!(text.contains("(2, .controls),"), "the fixture's pane moved");
    open.program = Some((name, text.replace("(2, .controls),", "")));
    Page::open(open)
}

#[test]
fn a_choice_control_with_no_form_drawn_fails_instead_of_saying_ok() {
    let mut page = lens_without_controls();
    let number = page.run_script("control name=design.sensor value=20");
    assert!(
        matches!(&number.blocks[0].status, Status::Error { .. }),
        "a number Control with no form fails: {}",
        batch_text(&number)
    );
    let choice = page.run_script("control name=design.format value=.apsC");
    assert!(
        matches!(&choice.blocks[0].status, Status::Error { .. }),
        "a choice Control with no form fails as a number one does, it did nothing: {}",
        batch_text(&choice)
    );
    assert!(edits(&choice).is_empty(), "{}", batch_text(&choice));
}
