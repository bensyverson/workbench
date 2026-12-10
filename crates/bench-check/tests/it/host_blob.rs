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
fn a_file_control_has_no_max_and_no_target() {
    refuses(&file_ui("  control rom = .file(max: 3)"), codes::LABEL);
}
