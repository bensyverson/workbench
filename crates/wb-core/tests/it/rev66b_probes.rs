//! Probes from the review of the session 66 commits (rev66b).

use wb_core::Session;
use wb_core::texts::{Doc, Open, PackageDoc};

const MAIN: &str = "bench 1\nfn one() -> int { return 1 }\n";
const LANG: &str = "bench 1\nlet pi = 3\n";
const HASH: &str = "sha256-poCJyz7xME01rnlyZDYSje9b9xJ/drhcWTvv/tr8Y8g=";

fn doc(path: &str, text: &str) -> Doc {
    Doc {
        path: path.into(),
        bytes: text.as_bytes().to_vec(),
    }
}

fn open() -> Open {
    let manifest = format!(
        "{{\"name\": \"lang\", \"version\": \"0.1.0\", \"modules\": [\"lang.bench\"], \"files\": {{\"lang.bench\": \"{HASH}\"}}}}"
    );
    Open {
        book: Vec::new(),
        program: Some(("main.bench".into(), MAIN.into())),
        packages: vec![PackageDoc {
            label: "lang".into(),
            files: vec![doc("wb-package.json", &manifest), doc("lang.bench", LANG)],
        }],
    }
}

/// A Debugger mark in a file that is not the shown one shows that file; the box must take its whole text, as a picked file does.
#[test]
fn a_mark_in_another_file_replaces_the_boxs_text() {
    let mut s = Session::new().with_remote_runs();
    s.init();
    s.load_texts(open(), 0.0);
    let name = (0..s.texts().len())
        .map(|i| s.texts().get(i).unwrap().path.clone())
        .find(|p| p.ends_with("lang.bench"))
        .expect("the package file");
    let hash = wb_abi::text_hash(LANG.encode_utf16());
    let f = s.mark(&name, 8, 11, hash, 1.0).expect("a frame");
    assert_eq!(s.texts().shown(), 1);
    let step = f.edit.expect("an edit");
    assert_eq!(
        (step.start, step.del, step.text.len()),
        (0, MAIN.encode_utf16().count() as u32, LANG.encode_utf16().count()),
        "the box still holds the Program: it must take the whole shown text"
    );
    assert_eq!(step.caret, 8, "with the caret at the mark");
}
