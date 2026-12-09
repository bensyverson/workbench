//! Download package through the session (leaf GUsoRN): the bundle of the shown file's package under a tag, the outcome's line
//! in the bar, and the zip when the platform refuses the extension.

use wb_abi::schema::{event, save_outcome};
use wb_abi::{Frame, Request};
use wb_core::Session;
use wb_core::texts::{Doc, Open, PackageDoc};
use wb_package::{Files, write_bundle};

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
    PackageDoc {
        label: "lang".into(),
        files: vec![
            doc("wb-package.json", &manifest),
            doc("lang.bench", "bench 1\nlet pi = 3\n"),
        ],
    }
}

fn opened() -> Session {
    let mut s = Session::new().with_remote_runs();
    s.init();
    s.load_texts(
        Open {
            book: Vec::new(),
            program: Some(("main.bench".into(), "bench 1\n".into())),
            packages: vec![package()],
        },
        0.0,
    );
    s
}

fn downloads(f: &Frame) -> Vec<(&str, u32, &[u8], u32)> {
    f.requests
        .iter()
        .filter_map(|r| match r {
            Request::Download { name, mime, bytes, tag } => Some((name.as_str(), *mime, bytes.as_slice(), *tag)),
            _ => None,
        })
        .collect()
}

fn click(s: &mut Session, key: &str) -> Frame {
    let id = s.pane_node(key).unwrap_or_else(|| panic!("no {key} button"));
    s.event(id, event::CLICK, 0, 0.0)
}

#[test]
fn download_package_offers_the_bundle_of_the_shown_files_package_under_a_tag() {
    let mut s = opened();
    // the Program is shown: it has no package, so the button is off and a click offers nothing
    assert!(downloads(&click(&mut s, "download_package")).is_empty());
    let id = s.pane_node("file").unwrap();
    s.event(id, event::CHANGE, 2, 0.0);
    let f = click(&mut s, "download_package");
    let d = downloads(&f);
    assert_eq!(d.len(), 1, "{:?}", f.requests);
    let mut files = Files::new();
    files.insert("lang.bench".into(), b"bench 1\nlet pi = 3\n".to_vec());
    files.insert("wb-package.json".into(), package().files[0].bytes.clone());
    assert_eq!(d[0].0, "lang.bundle.json");
    assert_eq!(d[0].2, write_bundle(&files).as_bytes());
    assert_ne!(d[0].3, 0);
}

#[test]
fn the_outcome_line_says_how_it_came_out_and_a_refused_extension_is_zipped() {
    let mut s = opened();
    let id = s.pane_node("file").unwrap();
    s.event(id, event::CHANGE, 2, 0.0);
    let f = click(&mut s, "download_package");
    let tag = downloads(&f)[0].3;
    let f = s.saved(tag, save_outcome::REFUSED, "rejected_extension", 0.0).unwrap();
    let again = downloads(&f);
    assert_eq!(again.len(), 1, "{:?}", f.requests);
    assert_eq!(again[0].0, "lang.bundle.json.zip");
    let tag = again[0].3;
    let f = s.saved(tag, save_outcome::SAVED, "", 0.0).unwrap();
    assert!(downloads(&f).is_empty());
    let line = s.download_line();
    assert!(line.starts_with("saved lang.bundle.json.zip"), "{line}");
    assert!(s.bar_markup().contains(line), "the line is beside the button");
}
