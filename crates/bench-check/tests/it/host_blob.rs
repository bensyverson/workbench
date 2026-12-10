//! A `Blob` is the host's: code never makes one (bench/HOST.md `[host.blob]`, A100), and a `File` holds one.

use crate::common;

use bench_check::*;
use common::*;

#[test]
fn code_that_writes_a_blob_is_refused() {
    refuses(
        "use host { Blob }\nfn f() -> Blob { return Blob(size: 0, hash: \"\") }",
        codes::BLOB_MADE,
    );
}

#[test]
fn a_file_written_in_code_is_accepted_only_with_a_blob_it_was_given() {
    accepts("use host { File, Blob }\nfn f(b: Blob) -> File { return File(name: \"a\", media: \"\", blob: b) }");
}

#[test]
fn a_blob_is_read_copied_and_compared_in_code() {
    accepts(
        "use host { Blob, asBytes, window, asText }\n\
         fn f(a: Blob, b: Blob) -> bool { return a == b && a.size > 0 && a.asBytes().count == b.window(0, 4).count && a.asText() != none }",
    );
}

#[test]
fn a_record_of_the_same_name_in_the_program_is_not_the_hosts() {
    accepts("record Blob { size: i64, hash: String }\nfn f() -> Blob { return Blob(size: 0, hash: \"\") }");
}

const FILE_HEAD: &str = "use host { File }\nuse view { Node }\n\
record State { n: int }\n\
record Other { value: int in 0...9 = 0 }\n\
pub builder B { speed: int in 1...5 = 1 }\n\
pub language B {\n\
  fn init(p: B) -> State { return State(n: 0) }\n\
  fn step(st: inout State, p: B, rom: [File max 2], other: [Other max 2]) { st.n += rom.count }\n\
}\n";

fn file_ui(body: &str) -> String {
    format!("{FILE_HEAD}pub ui B {{\n{body}\n}}\n")
}

ok!(
    a_file_control_plays_the_files_input,
    "host.file-control",
    &file_ui("  control rom = .file(accept: [\".ch8\", \"image/*\"], multiple: true)")
);

ok!(
    a_file_control_takes_no_arguments,
    "host.file-control",
    &file_ui("  control rom = .file()")
);

#[test]
fn a_file_control_over_another_record_is_a_file_control_error() {
    refuses(&file_ui("  control other = .file()"), codes::FILE_CONTROL);
}

#[test]
fn a_file_control_over_a_lookalike_record_is_a_file_control_error() {
    let src = "use host { File }\nuse view { Node }\n\
record State { n: int }\n\
record Fake { name: int, media: int, blob: int }\n\
pub builder B { speed: int in 1...5 = 1 }\n\
pub language B {\n\
  fn init(p: B) -> State { return State(n: 0) }\n\
  fn step(st: inout State, p: B, rom: [Fake max 2]) { st.n += rom.count }\n\
}\n\
pub ui B {\n  control rom = .file()\n}\n";
    refuses(src, codes::FILE_CONTROL);
}

#[test]
fn a_file_control_has_no_max_and_no_target() {
    refuses(&file_ui("  control rom = .file(max: 3)"), codes::LABEL);
}

#[test]
fn a_blob_made_by_an_anonymous_record_is_refused() {
    refuses(
        "use host { Blob }\nfn f() -> Blob { return .(size: 0, hash: \"\") }",
        codes::BLOB_MADE,
    );
    refuses(
        "use host { File }\nfn f() -> File { return File(name: \"\", media: \"\", blob: .(size: 0, hash: \"\")) }",
        codes::BLOB_MADE,
    );
    refuses(
        "use host { Blob }\nrecord R { b: Blob = .(size: 0, hash: \"\") }",
        codes::BLOB_MADE,
    );
}

#[test]
fn a_blobs_fields_are_never_written() {
    for src in [
        "use host { Blob }\nfn f(b: inout Blob) { b.hash = \"x\" }",
        "use host { Blob }\nfn f(a: Blob) -> Blob { var b = a\nb.size += 99\nreturn b }",
        "use host { File }\nfn f(a: File) -> File { var b = a\nb.blob.hash = \"zz\"\nreturn b }",
        "use host { Blob }\nfn f(xs: [Blob max 3]) -> [Blob max 3] { var ys = xs\nys[0].size = 5\nreturn ys }",
    ] {
        refuses(src, codes::BLOB_MADE);
    }
}

#[test]
fn a_blobs_field_is_never_passed_as_a_changing_place() {
    for src in [
        "use host { Blob }\nfn bump(x: inout i64) { x += 1 }\nfn f(a: Blob) -> Blob { var b = a\nbump(&b.size)\nreturn b }",
        "use host { File }\nfn bump(x: inout String) { x = \"z\" }\nfn f(a: File) -> File { var b = a\nbump(&b.blob.hash)\nreturn b }",
    ] {
        refuses(src, codes::BLOB_MADE);
    }
}

#[test]
fn a_blob_passed_inout_is_changed_only_by_a_callee_that_the_checker_refuses() {
    refuses(
        "use host { Blob }\nfn w(x: inout Blob) { x.size = 1 }\nfn f(a: Blob) -> Blob { var b = a\nw(&b)\nreturn b }",
        codes::BLOB_MADE,
    );
    accepts(
        "use host { Blob }\nfn w(x: inout Blob, y: Blob) { x = y }\nfn f(a: Blob, c: Blob) -> Blob { var b = a\nw(&b, c)\nreturn b }",
    );
}

#[test]
fn a_blob_is_still_copied_and_replaced_whole() {
    accepts(
        "use host { File, Blob }\nfn f(a: File, b: Blob) -> File { var c = a\nc.blob = b\nc.name = \"x\"\nreturn c }",
    );
    accepts("record Blob { size: i64, hash: String }\nfn f(b: inout Blob) { b.size = 1\nb.hash = \"x\" }");
}

const GESTURE_HEAD: &str = "use host { File }\nuse view { Node, View, el, text, pick, drop, send }\n\
record State { n: int }\n\
record Tap { go: bool }\n\
pub builder B { speed: int in 1...5 = 1 }\n\
pub language B {\n\
  fn init(p: B) -> State { return State(n: 0) }\n\
  fn step(st: inout State, p: B, rom: [File max 2], tap: [Tap max 2]) { st.n += rom.count + tap.count }\n\
}\n\
pub ui B {\n\
  control rom = .file()\n\
  control tap = .buttons()\n";

fn gesture_ui(attrs: &str) -> String {
    format!(
        "{GESTURE_HEAD}  fn board(st: State, p: B, v: View) -> Node {{ return el(.div, .({attrs}), [text(\"x\")]) }}\n}}\n"
    )
}

ok!(
    pick_and_drop_name_a_file_control,
    "host.gestures",
    &gesture_ui("on: pick(rom), drop: drop(rom)")
);

#[test]
fn pick_on_a_control_that_is_not_a_file_control_is_a_file_gesture_error() {
    refuses(&gesture_ui("on: pick(tap)"), codes::FILE_GESTURE);
}

#[test]
fn drop_on_a_control_that_is_not_a_file_control_is_a_file_gesture_error() {
    refuses(&gesture_ui("drop: drop(tap)"), codes::FILE_GESTURE);
}
