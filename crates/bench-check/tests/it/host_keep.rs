//! HOST.md `[host.keep]`: a `keep` field is a field of the state record (A092), holds anything the state can cross a
//! rebuild with, a `Blob` included, is not also `persist` or `out` (A094), and has no size cap.

use bench_check::*;

fn program(decls: &str, fields: &str) -> String {
    format!(
        "bench 1\nuse host {{ Blob, File }}\n{decls}\nrecord St {{ {fields} }}\npub builder B {{ n: int = 1 }}\n\
         pub language B {{\n  fn init(p: B) -> St {{ return St() }}\n  fn step(st: inout St, p: B) {{ }}\n}}\n"
    )
}

fn codes_of(text: &str) -> Vec<String> {
    check_source(text)
        .diagnostics
        .iter()
        .map(|d| d.diagnostic.code.to_string())
        .collect()
}

fn ok(decls: &str, fields: &str) {
    let text = program(decls, fields);
    let c = check_source(&text);
    assert!(c.ok(), "{text}\n{:?}", c.diagnostics);
}

fn refused(code: &str, decls: &str, fields: &str) {
    let text = program(decls, fields);
    let got = codes_of(&text);
    assert!(got.contains(&code.to_string()), "{code} for {fields}: {got:?}");
}

#[test]
fn a_kept_file_or_blob_and_unbounded_data_are_allowed() {
    ok(
        "record Doc { file: File? = none, rows: [[String]] = [] }\nunion U { empty, held(file: File) }",
        "keep a: Blob? = none, keep b: [File max 2] = [], keep d: Doc = Doc(), keep u: U = .empty,\n\
         keep h: [String: int] = [], keep text: String = \"\"",
    );
}

#[test]
fn keep_is_still_a_field_name() {
    ok("", "keep: int = 0");
}

#[test]
fn keep_off_the_state_record_is_a092() {
    refused("A092", "record Other { keep n: int = 0 }", "o: Other = Other()");
    refused("A092", "pub builder C { keep n: int = 0 }", "a: int = 0");
    refused("E001", "union U { one(keep n: int) }", "a: int = 0");
    // a record the state holds
    let text = "bench 1\nrecord Inner { keep n: int = 0 }\nrecord St { inner: Inner = Inner() }\n\
         pub builder A { n: int = 1 }\npub builder B { n: int = 1 }\n\
         pub language A {\n  fn init(p: A) -> Inner { return Inner() }\n}\n\
         pub language B {\n  fn init(p: B) -> St { return St() }\n}\n";
    assert!(codes_of(text).contains(&"A092".to_string()), "{:?}", codes_of(text));
}

#[test]
fn persist_and_keep_on_one_field_is_a094_and_so_is_keep_out() {
    refused("A094", "", "persist keep n: int = 0");
    refused("A094", "", "keep out n: int = 0");
    // each mark on its own field is fine
    ok("", "persist a: int = 0, keep b: int = 0, out c: int = 0");
}
