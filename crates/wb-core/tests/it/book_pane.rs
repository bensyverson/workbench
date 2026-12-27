//! The Book pane (leaf `AdtNby`, second half): a workbench's book drawn in the page, its links acting on the bench. Driven
//! through the headless page, which joins the editor core and the run worker as the page does, so a click here is the
//! page's click: the pane's `ACTIVATE` goes to the editor core, which resolves the link as `wb run` would and does it or
//! forwards it to the run worker.

use std::path::{Path, PathBuf};
use wb_core::headless::Page;
use wb_core::page::{PANE_BOOK, PANE_EDITOR};
use wb_core::texts::{Doc, Open, PackageDoc};

fn examples() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples")
}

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

/// Lens Bench as a bundled page carries it: the entry, its packages and its book.
pub(crate) fn lens_bench() -> Open {
    let root = examples().join("lens-bench");
    let text = std::fs::read_to_string(root.join("lens-bench.bench")).expect("the entry");
    let mut labels: Vec<_> = std::fs::read_dir(root.join("packages"))
        .expect("packages")
        .map(|e| e.expect("entry").path())
        .collect();
    labels.sort();
    let mut packages = Vec::new();
    for p in labels {
        let mut files = Vec::new();
        collect(&p, &p, &mut files);
        files.sort_by(|a, b| a.path.cmp(&b.path));
        packages.push(PackageDoc {
            label: p.file_name().unwrap().to_string_lossy().into_owned(),
            files,
        });
    }
    let mut book: Vec<Doc> = std::fs::read_dir(root.join("book"))
        .expect("a book")
        .flatten()
        .map(|e| Doc {
            path: format!("book/{}", e.file_name().to_string_lossy()),
            bytes: std::fs::read(e.path()).expect("a page"),
        })
        .collect();
    book.sort_by(|a, b| a.path.cmp(&b.path));
    Open {
        program: Some(("lens-bench.bench".into(), text)),
        packages,
        book,
    }
}

/// A small Program with a param, a choice and a button, and a book of two pages written for it.
fn dev(pages: &[(&str, &str)]) -> Open {
    let text = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/it/headless_verbs.bench"))
        .expect("the fixture");
    Open {
        program: Some(("dev.bench".into(), text)),
        packages: Vec::new(),
        book: pages
            .iter()
            .map(|(p, t)| Doc {
                path: (*p).to_owned(),
                bytes: t.as_bytes().to_vec(),
            })
            .collect(),
    }
}

fn entry_text(p: &Page) -> String {
    p.session().texts().entry().expect("a Program").model.text.clone()
}

#[test]
fn a_workbench_with_a_book_opens_the_quick_start_in_the_editors_tile_in_front() {
    let page = Page::open(lens_bench());
    let s = page.session();
    assert!(s.dock().panes().iter().any(|p| p.id == PANE_BOOK && p.title == "Book"));
    let layout = s.dock().layout();
    let tile = layout.tile_of(PANE_EDITOR).expect("the editor's tile");
    assert!(tile.views.contains(&PANE_BOOK), "{:?}", tile.views);
    assert_eq!(
        tile.active,
        Some(PANE_BOOK),
        "the Book pane is in front on a first visit"
    );
    let md = s.book_markup();
    assert!(md.contains("Quick Start"), "{md}");
    assert!(md.contains("data-wb-link=\"wb:set?param=fnumber&amp;value=8\""), "{md}");
    let bar = s.bar_markup();
    assert!(
        bar.contains("Book"),
        "the picker lists the book's files under a Book heading: {bar}"
    );
    assert!(bar.contains("quick-start.md"), "{bar}");
}

#[test]
fn a_workbench_with_no_book_has_no_book_pane() {
    let page = Page::open(dev(&[]));
    assert!(page.session().dock().panes().iter().all(|p| p.id != PANE_BOOK));
    assert_eq!(page.session().book_markup(), "");
}

#[test]
fn a_set_link_writes_the_literal_as_one_undoable_edit_and_a_refused_link_says_why_and_changes_nothing() {
    let mut page = Page::open(dev(&[(
        "book/quick-start.md",
        "# Quick Start\n\nTry [gain 2](wb:set?param=gain&value=2) or [nothing](wb:set?param=nosuch&value=1).\n",
    )]));
    let before = entry_text(&page);
    let depth = page.session().texts().history().depths().0;
    assert!(page.click_book_link("wb:set?param=nosuch&value=1"));
    assert_eq!(entry_text(&page), before, "a refused link changes nothing");
    let md = page.session().book_markup();
    assert!(md.contains("That link did nothing"), "{md}");
    assert!(md.contains("nosuch"), "{md}");
    assert!(page.click_book_link("wb:set?param=gain&value=2"));
    let after = entry_text(&page);
    assert!(after.contains("let gain = param(2"), "{after}");
    assert_eq!(page.session().texts().history().depths().0, depth + 1);
    assert!(
        !page.session().book_markup().contains("That link did nothing"),
        "the next link that works clears the note"
    );
}

#[test]
fn an_open_link_opens_a_program_of_the_file_and_a_package_example_and_the_book_stays() {
    let mut page = Page::open(dev(&[(
        "book/quick-start.md",
        "# Q\n\nSee [the other](wb:open?name=other) and [the first](wb:open?name=dev).\n",
    )]));
    assert!(page.click_book_link("wb:open?name=other"));
    assert_eq!(page.session().programs().1, Some("other"));
    assert!(page.click_book_link("wb:open?name=dev"));
    assert_eq!(page.session().programs().1, Some("dev"));

    let mut page = Page::open(lens_bench());
    assert!(page.click_book_link("wb:open?name=singlet"));
    let s = page.session();
    assert_eq!(s.texts().shown_path(), Some("examples/singlet.bench"));
    assert!(
        s.book_markup().contains("Quick Start"),
        "the book stays with the workbench"
    );
}

#[test]
fn control_and_action_links_reach_the_run_worker_and_play_the_form() {
    let mut page = Page::open(dev(&[(
        "book/quick-start.md",
        "# Q\n\n[cone](wb:control?name=shape&value=.cone) [fire](wb:control?name=pads&press=fire) [five](wb:action?name=rateFive)\n",
    )]));
    assert!(page.click_book_link("wb:control?name=shape&value=.cone"));
    assert!(page.click_book_link("wb:action?name=rateFive"));
    let b = page.run_script("wait for=1\nprint\n");
    assert!(!b.failed());
    let text = wb_core::headless::batch_text(&b);
    assert!(text.contains("rate 5.0"), "the action's edit landed: {text}");
    // the shape Control writes through its `to:`: the Program's text is now `.cone`
    assert!(entry_text(&page).contains(".cone"), "{}", entry_text(&page));
}

#[test]
fn a_show_link_brings_a_pane_to_front_and_a_reveal_link_shows_the_file_with_the_caret_there() {
    let mut page = Page::open(dev(&[(
        "book/quick-start.md",
        "# Q\n\n[run](wb:show?pane=run) [text](wb:reveal?file=dev.bench&name=gain) [edit](wb:edit?file=dev.bench&find=rate(1.0).shape&with=rate(3.0).shape)\n",
    )]));
    assert!(page.click_book_link("wb:show?pane=run"));
    let s = page.session();
    let layout = s.dock().layout();
    assert_eq!(
        layout.tile_of(wb_core::page::PANE_RUN).and_then(|t| t.active),
        Some(wb_core::page::PANE_RUN)
    );
    assert!(page.click_book_link("wb:reveal?file=dev.bench&name=gain"));
    assert_eq!(page.session().texts().shown_path(), Some("dev.bench"));
    assert_eq!(
        page.session()
            .dock()
            .layout()
            .tile_of(PANE_EDITOR)
            .and_then(|t| t.active),
        Some(PANE_EDITOR),
        "the Editor is in front"
    );
    assert!(page.click_book_link("wb:edit?file=dev.bench&find=rate(1.0).shape&with=rate(3.0).shape"));
    assert!(entry_text(&page).contains("rate(3.0).shape"));
}

#[test]
fn the_pages_are_turned_and_a_page_edited_in_the_editor_is_drawn_again() {
    let mut page = Page::open(dev(&[
        (
            "book/quick-start.md",
            "# Quick\n\nFirst page. [next](wb:book?page=two)\n",
        ),
        ("book/two.md", "# Second\n\nThe second page.\n"),
    ]));
    assert!(page.session().book_markup().contains("First page"));
    assert!(page.click_book_link("wb:book?page=two"));
    let md = page.session().book_markup();
    assert!(md.contains("The second page") && !md.contains("First page"), "{md}");
    // the book's file is a text of the page: edited like any, it draws again with no run asked
    let at = (0..page.session().texts().len())
        .find(|i| page.session().texts().get(*i).is_some_and(|t| t.path == "book/two.md"))
        .expect("the book's file is in the picker");
    assert_eq!(
        page.session().texts().get(at).map(|t| t.role),
        Some(wb_core::texts::Role::Book)
    );
    page.edit_text(at, "# Second\n\nThe second page, edited.\n");
    assert!(page.session().book_markup().contains("edited"));
}

#[test]
fn editing_a_page_of_the_book_asks_no_check_and_no_run() {
    use wb_abi::Request;
    let mut s = wb_core::Session::new().with_remote_runs();
    let _ = s.init();
    let first = s.load_texts(dev(&[("book/quick-start.md", "# Q\n\nText.\n")]), 0.0);
    let _ = first;
    let _ = s.tick(1000.0);
    let at = (0..s.texts().len())
        .find(|i| s.texts().get(*i).is_some_and(|t| t.path == "book/quick-start.md"))
        .expect("the book's file");
    let _ = s.show_text(at, 1000.0);
    let units: Vec<u16> = "# Q\n\nText, changed.\n".encode_utf16().collect();
    let f = s.replace_text(&units, units.len(), 2000.0);
    let runs = |f: &wb_abi::Frame| f.requests.iter().filter(|r| matches!(r, Request::Run { .. })).count();
    assert_eq!(runs(&f), 0);
    let later = s.tick(5000.0);
    assert_eq!(later.as_ref().map_or(0, runs), 0, "no settle was due");
    assert!(s.book_markup().contains("changed"));
}

#[test]
fn a_book_cell_places_the_pane_and_an_unplaced_one_joins_the_editors_tile_in_front() {
    use wb_abi::PageCell;
    use wb_core::page::{with_book_first, workbench_layout};
    let known = [wb_core::page::PANE_EDITOR, wb_core::page::PANE_RUN, PANE_BOOK];
    let placed = PageCell::Row(vec![
        (1, PageCell::Pane(".book".into())),
        (1, PageCell::Pane(".editor".into())),
    ]);
    let layout = with_book_first(workbench_layout(&placed, &[]).normalize(&known), &known);
    let (book, editor) = (
        layout.tile_of(PANE_BOOK).unwrap().id,
        layout.tile_of(PANE_EDITOR).unwrap().id,
    );
    assert_ne!(
        book, editor,
        "a `.book` cell is the author's placement, left as written"
    );
    let unplaced = PageCell::Pane(".editor".into());
    let layout = with_book_first(workbench_layout(&unplaced, &[]).normalize(&known), &known);
    let tile = layout.tile_of(PANE_EDITOR).unwrap();
    assert!(tile.views.contains(&PANE_BOOK));
    assert_eq!(tile.active, Some(PANE_BOOK));
}

/// A run log of `dev`: a Control's edit of the literal is among its inputs, so a page that plays it lands on `rate 4.0`.
fn story_log() -> Vec<u8> {
    use wb_core::headless::Row;
    let mut first = Page::open(dev(&[]));
    let b = first.run_script("control name=rate value=4\nwait for=1\nprint\nrecord file=r.json\n");
    let rec = b
        .blocks
        .iter()
        .flat_map(|bl| bl.rows.iter())
        .find_map(|r| match r {
            Row::File { bytes, .. } => Some(wb_base::parse(&String::from_utf8_lossy(bytes)).expect("a record")),
            _ => None,
        })
        .expect("a record");
    wb_base::canonical(&rec.get("log").cloned().expect("a log")).into_bytes()
}

#[test]
fn a_play_link_plays_the_log_in_the_page_core_and_the_run_lands_where_the_story_did() {
    let mut open = dev(&[("book/quick-start.md", "# Q\n\n[replay](wb:play?log=book/story.json)\n")]);
    open.book.push(Doc {
        path: "book/story.json".into(),
        bytes: story_log(),
    });
    let mut page = Page::open(open);
    assert!(page.click_book_link("wb:play?log=book/story.json"));
    let md = page.session().book_markup();
    assert!(!md.contains("That link did nothing"), "{md}");
    let b = page.run_script("print\n");
    assert!(
        wb_core::headless::batch_text(&b).contains("rate 4.0"),
        "{}",
        wb_core::headless::batch_text(&b)
    );
    assert!(entry_text(&page).contains(".rate(4.0)"), "{}", entry_text(&page));
}

#[test]
fn an_at_link_turns_to_the_page_and_marks_the_heading_to_scroll_to_once() {
    let mut page = Page::open(dev(&[
        (
            "book/quick-start.md",
            "# Quick\n\n[there](wb:book?page=two&at=the-second-part) [plain](wb:book?page=two)\n",
        ),
        (
            "book/two.md",
            "# Second\n\n[back](wb:book?page=quick-start)\n\nIntro.\n\n## The first part\n\nA.\n\n## The second part\n\nB.\n",
        ),
    ]));
    assert!(page.click_book_link("wb:book?page=two"));
    assert!(
        !page.session().book_markup().contains("data-wb-reveal"),
        "a plain turn scrolls to nothing"
    );
    assert!(page.click_book_link("wb:book?page=quick-start"));
    assert!(page.click_book_link("wb:book?page=two&at=the-second-part"));
    let md = page.session().book_markup();
    assert!(md.contains("Intro"), "turned to the page: {md}");
    let at = md.find("data-wb-anchor=\"the-second-part\"").expect("the heading");
    let tag_start = md[..at].rfind('<').unwrap();
    let tag_end = at + md[at..].find('>').unwrap();
    let tag = &md[tag_start..tag_end];
    assert!(
        tag.contains("data-wb-reveal"),
        "the heading asks to be scrolled to: {tag}"
    );
    assert_eq!(md.matches("data-wb-reveal").count(), 1, "only that heading: {md}");
}

#[test]
fn a_link_the_run_worker_cannot_do_says_why_in_the_pane() {
    let mut open = lens_bench();
    let (name, text) = open.program.take().expect("the entry");
    assert!(text.contains("(2, .controls),"), "the fixture's pane moved");
    open.program = Some((name, text.replace("(2, .controls),", "")));
    open.book = vec![Doc {
        path: "book/quick-start.md".into(),
        bytes: b"# Q\n\n[wider](wb:control?name=design.sensor&value=20)\n".to_vec(),
    }];
    let mut page = Page::open(open);
    assert!(page.click_book_link("wb:control?name=design.sensor&value=20"));
    let md = page.session().book_markup();
    assert!(
        md.contains("That link did nothing"),
        "the run's refusal reaches the pane: {md}"
    );
    assert!(md.contains("design.sensor"), "{md}");
}
