//! A single-file page's `wb-docs` list holds a file that is not text as base64 in its own entry, and reads it back byte for
//! byte; a page written before that (all text) still opens, and an entry the reader cannot trust is refused, never guessed.

use wb_core::texts::open_from_docs;

const OLD_PAGE: &str = r##"[{"name":"a.bench","text":"bench 1\n"},{"name":"lib.bench","text":"bench 1\n// é","package":"geo"},{"name":"book/q.md","text":"# Q\n","role":"book"}]"##;

#[test]
fn a_page_of_text_only_documents_opens_as_it_always_did() {
    let open = open_from_docs(OLD_PAGE).expect("an old page");
    assert_eq!(open.program, Some(("a.bench".into(), "bench 1\n".into())));
    assert_eq!(open.packages[0].files[0].bytes, "bench 1\n// \u{e9}".as_bytes());
    assert_eq!(open.book[0].bytes, b"# Q\n");
}

#[test]
fn a_base64_entry_is_the_files_own_bytes() {
    // 0x89 'P' 'N' 'G' 0xFF 0x00
    let json = r#"[{"name":"a.bench","text":"bench 1\n"},{"name":"cat.png","encoding":"base64","data":"iVBORwL/AA==","package":"pic"}]"#;
    let open = open_from_docs(json).expect("a page");
    assert_eq!(open.packages[0].files[0].path, "cat.png");
    assert_eq!(
        open.packages[0].files[0].bytes,
        [0x89, b'P', b'N', b'G', 0x02, 0xFF, 0x00]
    );
}

#[test]
fn an_encoding_it_does_not_know_or_base64_that_is_not_is_refused() {
    let entry = |encoding: &str, data: &str| {
        format!(
            r#"[{{"name":"a.bench","text":"bench 1\n"}},{{"name":"x.bin","encoding":"{encoding}","data":"{data}","package":"p"}}]"#
        )
    };
    assert!(
        open_from_docs(&entry("base64", "AAAA")).is_some(),
        "the good case opens"
    );
    assert!(
        open_from_docs(&entry("base64", "AA*A")).is_none(),
        "a character outside base64"
    );
    assert!(
        open_from_docs(&entry("base64", "A")).is_none(),
        "a length no base64 has"
    );
    assert!(
        open_from_docs(&entry("hex", "00ff")).is_none(),
        "an encoding nobody defined"
    );
    assert!(
        open_from_docs(&entry("gzip", "AAAA")).is_none(),
        "no gzip: pictures barely compress"
    );
    let no_data = r#"[{"name":"a.bench","text":"bench 1\n"},{"name":"x.bin","encoding":"base64","package":"p"}]"#;
    assert!(open_from_docs(no_data).is_none(), "an encoding with nothing to decode");
}
