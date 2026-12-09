//! Review probes for the Book pane commit (2c59391f).

use std::path::Path;
use wb_abi::Request;
use wb_core::texts::{Doc, Open};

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

fn runs(f: &wb_abi::Frame) -> usize {
    f.requests.iter().filter(|r| matches!(r, Request::Run { .. })).count()
}

/// Undoing an edit of a book page is an edit of a book page: it asks no check and no run.
#[test]
fn undoing_a_page_edit_asks_no_run() {
    let mut s = wb_core::Session::new().with_remote_runs();
    let _ = s.init();
    let _ = s.load_texts(dev(&[("book/quick-start.md", "# Q\n\nText.\n")]), 0.0);
    let _ = s.tick(1000.0);
    let at = (0..s.texts().len())
        .find(|i| s.texts().get(*i).is_some_and(|t| t.path == "book/quick-start.md"))
        .expect("the book's file");
    let _ = s.show_text(at, 1000.0);
    let units: Vec<u16> = "# Q\n\nText, changed.\n".encode_utf16().collect();
    let _ = s.replace_text(&units, units.len(), 2000.0);
    let _ = s.tick(5000.0);
    let undone = s.undo(6000.0).expect("an undo");
    assert_eq!(runs(&undone), 0);
    let later = s.tick(9000.0);
    assert_eq!(later.as_ref().map_or(0, runs), 0, "the undo of a page edit asked a run");
}

/// What must still work: undoing an edit of the Program asks a run.
#[test]
fn undoing_a_program_edit_still_asks_a_run() {
    let mut s = wb_core::Session::new().with_remote_runs();
    let _ = s.init();
    let _ = s.load_texts(dev(&[("book/quick-start.md", "# Q\n\nText.\n")]), 0.0);
    let _ = s.tick(1000.0);
    let _ = s.show_text(0, 1000.0);
    let mut text: Vec<u16> = s.texts().model().text.encode_utf16().collect();
    text.extend("\n// edit\n".encode_utf16());
    let _ = s.replace_text(&text, text.len(), 2000.0);
    let _ = s.tick(5000.0);
    let _ = s.undo(6000.0).expect("an undo");
    let later = s.tick(9000.0);
    assert_eq!(
        later.as_ref().map_or(0, runs),
        1,
        "the undo of a Program edit asks a run"
    );
}

#[test]
fn a_hostile_value_survives_the_url_the_run_worker_is_sent() {
    use wb_verbs::{Surface, parse_url};
    let url = "wb:control?name=pick&value=a%26b%3Dc%25d%2Be%23f%0Ag%20h%C3%BC";
    let c = parse_url(url, Surface::Link).unwrap();
    let again = parse_url(&c.to_url(), Surface::Link).unwrap();
    assert_eq!(c.get("value"), again.get("value"));
    assert_eq!(c.get("value"), Some("a&b=c%d+e#f\ng hü"));
}
