//! Open on a Preset (leaf GUsoRN): the run worker asks the editor core to open a package's example alone as the Program, in
//! a new history.

use wb_core::Session;
use wb_core::texts::{Doc, Open, PackageDoc};

fn doc(path: &str, text: &str) -> Doc {
    Doc {
        path: path.into(),
        bytes: text.as_bytes().to_vec(),
    }
}

fn opened() -> Session {
    let mut s = Session::new().with_remote_runs();
    s.init();
    s.load_texts(
        Open {
            book: Vec::new(),
            program: Some(("main.bench".into(), "bench 1\n".into())),
            packages: vec![PackageDoc {
                label: "lang".into(),
                files: vec![
                    doc("wb-package.json", "{}"),
                    doc("lang.bench", "bench 1\nexport fn pi() -> f64 { return 3.0 }\n"),
                    doc(
                        "ex.bench",
                        "bench 1\nuse lang { pi }\nfn main() -> f64 { return pi() }\n",
                    ),
                ],
            }],
        },
        0.0,
    );
    s
}

#[test]
fn an_example_opens_alone_as_the_program_with_a_new_history() {
    let mut s = opened();
    // an edit in the Program makes history the open must start over
    let hi: Vec<u16> = "// hi\n".encode_utf16().collect();
    s.edit(7, 7, &hi, 1.0).expect("an edit");
    assert!(s.texts().history().depths().0 > 0);
    let f = s
        .open_file("lang", 1, "ex.bench", 2.0)
        .expect("the example is in the package");
    assert!(String::from_utf16_lossy(&f.window.text).contains("fn main()"));
    assert_eq!(s.texts().get(0).unwrap().path, "ex.bench", "the example is the Program");
    assert_eq!(s.texts().history().depths(), (0, 0), "a new history");
    assert!(
        (0..s.texts().len()).any(|i| s.texts().get(i).unwrap().package.as_deref() == Some("lang")),
        "the package still opens beside it"
    );
}

#[test]
fn a_file_the_package_lacks_opens_nothing() {
    let mut s = opened();
    assert!(s.open_file("lang", 1, "nope.bench", 1.0).is_none());
    assert!(s.open_file("other", 1, "ex.bench", 1.0).is_none());
    assert_eq!(s.texts().get(0).unwrap().path, "main.bench");
}
