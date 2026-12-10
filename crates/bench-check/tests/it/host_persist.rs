//! HOST.md `[host.persist]`, `[host.persist-size]`: a `persist` field is a field of the state record (A092), holds plain
//! data (A093), is no `out` field (A094), and the whole of a state's kept fields is bounded within the cap by their types
//! (A101).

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
fn plain_data_of_every_kind_is_kept() {
    ok(
        "enum Mode { calm, loud }\nrecord Habit { name: String = \"\", done: [bool max 31] = [] }\n\
         union Pick { none, one(index: int) }",
        "persist a: int = 0, persist b: f64 = 0.5, persist c: String = \"\", persist d: bool = false,\n\
         persist e: Mode = .calm, persist f: Pick = .none, persist g: [Habit max 20] = [],\n\
         persist h: [String: int max 30] = [String: int](), persist i: i64 = 0, persist j: (int, String) = (0, \"\"),\n\
         persist k: Habit? = none, persist l: f64 in 0.0...1.0 = 0.5",
    );
}

#[test]
fn a_state_without_persist_is_as_it_was() {
    // a field may still be called `persist`, and an unbounded list is fine in a field that is not kept
    ok("", "persist: int = 0, history: [int] = []");
}

#[test]
fn persist_on_a_record_that_is_not_the_state_is_a092() {
    refused("A092", "record Other { persist n: int = 0 }", "o: Other = Other()");
}

#[test]
fn persist_on_a_record_the_state_holds_is_a092_even_when_it_is_another_program_s_state() {
    let text = "bench 1\nrecord Inner { persist n: int = 0 }\nrecord St { inner: Inner = Inner() }\n\
         pub builder A { n: int = 1 }\npub builder B { n: int = 1 }\n\
         pub language A {\n  fn init(p: A) -> Inner { return Inner() }\n}\n\
         pub language B {\n  fn init(p: B) -> St { return St() }\n}\n";
    assert!(codes_of(text).contains(&"A092".to_string()), "{:?}", codes_of(text));
}

#[test]
fn persist_on_a_builder_field_is_a092_and_a_union_case_takes_no_mark() {
    // a case's field takes no word before its name, so this does not parse
    refused("E001", "union U { one(persist n: int) }", "persist a: int = 0");
    refused("A092", "pub builder C { persist n: int = 0 }", "a: int = 0");
}

#[test]
fn a_kept_blob_or_file_or_anything_holding_one_is_a093() {
    refused("A093", "", "persist b: Blob? = none");
    refused("A093", "", "persist f: [File max 2] = []");
    refused("A093", "record Doc { file: File? = none }", "persist d: Doc = Doc()");
    refused("A093", "union U { empty, held(file: File) }", "persist u: U = .empty");
    // the same field not kept is fine
    ok("", "b: Blob? = none");
}

#[test]
fn a_kept_node_is_a093() {
    let text = "bench 1\nuse view { Node }\nrecord St { persist n: [Node max 2] = [] }\npub builder B { n: int = 1 }\n\
         pub language B {\n  fn init(p: B) -> St { return St() }\n}\n";
    assert!(codes_of(text).contains(&"A093".to_string()), "{:?}", codes_of(text));
}

#[test]
fn persist_with_out_is_a094_in_either_order() {
    refused("A094", "", "persist out a: int = 0");
    refused("A094", "", "out persist a: int = 0");
}

#[test]
fn a_kept_list_or_map_without_a_max_is_a101() {
    refused("A101", "", "persist a: [int] = []");
    refused("A101", "", "persist a: [String: int] = [String: int]()");
    refused("A101", "record R { xs: [int] = [] }", "persist a: R = R()");
    refused("A101", "", "persist a: [[int] max 4] = []");
}

#[test]
fn a_kept_set_or_bytes_or_recursive_value_is_a101() {
    refused("A101", "", "persist a: Set<int> = Set<int>()");
    refused("A101", "", "persist a: Bytes = Bytes()");
    refused(
        "A101",
        "union Tree { leaf, node(kids: [Tree max 2]) }",
        "persist t: Tree = .leaf",
    );
}

#[test]
fn a_type_that_can_pass_the_cap_is_a101_alone_or_summed() {
    // an i64 writes up to 22 bytes, so 5,000 of them pass 64 KiB and 2,000 do not
    refused("A101", "", "persist a: [i64 max 5000] = []");
    ok("", "persist a: [i64 max 2000] = []");
    // each field fits and the two together do not
    refused(
        "A101",
        "",
        "persist a: [i64 max 2000] = [], persist b: [i64 max 2000] = []",
    );
    // text counts 64 bytes a string (it has no `max`; the run holds the written value to the cap)
    refused("A101", "", "persist a: [String max 2000] = []");
    ok("", "persist a: [String max 500] = []");
    // a huge max does not overflow the arithmetic
    refused(
        "A101",
        "",
        "persist a: [[[i64 max 1000000000] max 1000000000] max 1000000000] = []",
    );
}

#[test]
fn the_cap_message_names_the_field_and_the_cap() {
    let text = program("", "persist hoard: [i64 max 5000] = []");
    let c = check_source(&text);
    let d = c
        .diagnostics
        .iter()
        .find(|d| d.diagnostic.code == "A101")
        .expect("A101");
    assert!(d.diagnostic.message.contains("hoard"), "{}", d.diagnostic.message);
    assert!(
        d.diagnostic.message.contains(&PERSIST_CAP.to_string()),
        "{}",
        d.diagnostic.message
    );
}
