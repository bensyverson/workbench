//! What a package file's bytes become in the page core: for a download, for a run (a `file <c>: Bytes` constant reads a
//! CSV's CRLFs as the file has them, as headless does) and through the single-file page.

use wb_core::texts::{Doc, Open, PackageDoc, Texts};

fn open_with(files: &[(&str, &[u8])]) -> Texts {
    Texts::open(Open {
        program: Some(("a.bench".into(), "bench 1\n".into())),
        packages: vec![PackageDoc {
            label: "p".into(),
            files: files
                .iter()
                .map(|(p, b)| Doc {
                    path: (*p).into(),
                    bytes: b.to_vec(),
                })
                .collect(),
        }],
        book: Vec::new(),
    })
}

fn run_bytes(t: &Texts, path: &str) -> Vec<u8> {
    t.run_files()
        .into_iter()
        .find(|f| f.path == format!("p/{path}"))
        .expect("a run file")
        .bytes
}

fn download(t: &Texts, path: &str) -> Vec<u8> {
    let i = (0..64)
        .find(|i| t.get(*i).is_some_and(|x| x.path == path))
        .expect("file");
    t.bytes(i)
}

#[test]
fn download_returns_every_files_own_bytes() {
    let cases: Vec<(&str, Vec<u8>)> = vec![
        ("bom.txt", b"\xEF\xBB\xBFhello\n".to_vec()),
        ("empty.dat", vec![]),
        ("crlf.csv", b"a,b\r\n1,2\r\n".to_vec()),
        ("mixed.csv", b"a,b\r\n1,2\n".to_vec()),
        ("trail.bin", b"abc\xFF".to_vec()),
        ("ascii.bin", vec![1, 2, 3, 4, 0x7f]),
    ];
    let files: Vec<(&str, &[u8])> = cases.iter().map(|(p, b)| (*p, b.as_slice())).collect();
    let t = open_with(&files);
    for (p, b) in &cases {
        assert_eq!(&download(&t, p), b, "download of {p}");
    }
}

#[test]
fn a_run_sees_the_same_bytes_as_the_file_is() {
    let cases: Vec<(&str, Vec<u8>)> = vec![
        ("bom.txt", b"\xEF\xBB\xBFhello\n".to_vec()),
        ("crlf.csv", b"a,b\r\n1,2\r\n".to_vec()),
        ("trail.bin", b"abc\xFF".to_vec()),
        ("ascii.bin", vec![1, 2, 3, 4, 0x7f]),
    ];
    let files: Vec<(&str, &[u8])> = cases.iter().map(|(p, b)| (*p, b.as_slice())).collect();
    let t = open_with(&files);
    for (p, b) in &cases {
        assert_eq!(&run_bytes(&t, p), b, "run bytes of {p}");
    }
}

/// What the single-file page's `#wb-docs` holds, read back as the core reads it.
fn through_page(cases: &[(&str, Vec<u8>)]) -> Open {
    let mut docs = vec![wb_bundle::Doc::of_text("a.bench", "bench 1\n", None)];
    docs.extend(cases.iter().map(|(p, b)| wb_bundle::Doc {
        name: p,
        bytes: b,
        package: Some("p"),
    }));
    let page = wb_bundle::build(&[1], &docs, None);
    let at = page.find("id=\"wb-docs\"").expect("docs");
    let start = at + page[at..].find('>').unwrap() + 1;
    let json = &page[start..start + page[start..].find("</script>").unwrap()];
    wb_core::texts::open_from_docs(json).expect("the page's own list opens")
}

#[test]
fn a_single_file_page_reopens_every_file_with_its_bytes() {
    let cases: Vec<(&str, Vec<u8>)> = vec![
        ("bom.txt", b"\xEF\xBB\xBFhello\n".to_vec()),
        ("empty.dat", vec![]),
        ("crlf.csv", b"a,b\r\n1,2\r\n".to_vec()),
        ("lone_cr.txt", b"a\rb".to_vec()),
        ("nul.dat", vec![0, 1, 2, 0x7f]),
        ("trail.bin", b"abc\xFF".to_vec()),
        ("fffe.bin", b"\xEF\xBF\xBE\xEF\xBF\xBF".to_vec()),
        ("u2028.txt", "x\u{2028}y\u{2029}</script><!--".as_bytes().to_vec()),
        ("all.bin", (0..=255u8).collect()),
    ];
    let open = through_page(&cases);
    let files = &open.packages[0].files;
    assert_eq!(files.len(), cases.len());
    for (f, (p, b)) in files.iter().zip(&cases) {
        assert_eq!(&f.path, p);
        assert_eq!(&f.bytes, b, "{p}");
    }
}
