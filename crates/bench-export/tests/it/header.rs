//! The generated header: goldens for six Programs, every corpus Program's header compiled warning-free
//! (with its generated stub, run), the naming rule, and what is refused by name.

use crate::cc::{c_dir, compile, compilers, scratch};
use crate::fixtures::Fixture;
use bench_export::header::{Header, WB_H, header};
use std::path::{Path, PathBuf};
use std::process::Command;

fn make(fix: &mut Fixture) -> Result<Header, String> {
    header(fix.ck, &mut fix.eval, &fix.program).map_err(|e| e.to_string())
}

fn ok(fix: &mut Fixture) -> Header {
    make(fix).unwrap_or_else(|e| panic!("{}: {e}", fix.name))
}

/// `-std=c11 -Wall -Wextra -Werror -pedantic` on the stub and the main, with the header included twice,
/// then the stub's program run: with each compiler the machine has.
fn compiles(h: &Header) {
    let compilers = compilers();
    if compilers.is_empty() {
        eprintln!("no C compiler: skipped");
        return;
    }
    let dir = scratch(&format!("header-{}", h.prefix));
    let stub = h.stub();
    let write = |name: &str, text: &str| -> PathBuf {
        let p = dir.join(name);
        std::fs::write(&p, text).expect("write");
        p
    };
    write(&stub.header_name, &h.text);
    write("wb.h", WB_H);
    let lib = write(&format!("{}_stub.c", h.prefix), &stub.lib_c);
    let main = write(&format!("{}_use.c", h.prefix), &stub.use_c);
    for (name, exe) in compilers {
        let out = dir.join(format!("{}-{name}", h.prefix));
        let dir_s = dir.to_str().expect("utf-8");
        let flags = ["-pedantic", "-I", dir_s];
        if let Err(e) = compile(&exe, &[&lib, &main], &out, &flags) {
            panic!("{} ({name}) does not compile:\n{e}\n{}", h.prefix, h.text);
        }
        let ran = Command::new(&out).status().expect("runs");
        assert!(ran.success(), "{} ({name}): the stub's main failed", h.prefix);
    }
}

fn golden_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/headers")
}

/// The header equals the file checked in (`WB_BLESS=1` rewrites it: read the diff before committing).
fn golden(name: &str, h: &Header) {
    let path = golden_dir().join(format!("{name}.h"));
    if std::env::var("WB_BLESS").is_ok() {
        std::fs::create_dir_all(golden_dir()).expect("dir");
        std::fs::write(&path, &h.text).expect("write golden");
    }
    let want =
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e} (WB_BLESS=1 writes it)", path.display()));
    assert_eq!(
        h.text, want,
        "{name}: the header differs from its golden (WB_BLESS=1 rewrites it)"
    );
}

fn csv() -> Fixture {
    Fixture::example("csv-explorer", "program.bench")
}

fn scene() -> Fixture {
    Fixture::example_program("lens-bench", "lens-bench.bench", Some("stage"))
}

#[test]
fn golden_csv_explorer() {
    let h = ok(&mut csv());
    golden("csv", &h);
    compiles(&h);
}

#[test]
fn golden_habit_tracker() {
    let h = ok(&mut Fixture::example("habit-tracker", "habits.bench"));
    golden("habits", &h);
    compiles(&h);
}

#[test]
fn golden_epidemic() {
    let h = ok(&mut Fixture::example("epidemic", "epidemic.bench"));
    golden("town", &h);
    compiles(&h);
}

#[test]
fn golden_scene() {
    let h = ok(&mut scene());
    golden("stage", &h);
    compiles(&h);
}

#[test]
fn every_kind_compiles() {
    let h = ok(&mut Fixture::kinds());
    golden("b", &h);
    compiles(&h);
}

/// The stage 2 legs and the rest of the corpus that lowers.
#[test]
fn corpus_headers_compile() {
    let mut seen = 0;
    for mut fix in Fixture::corpus() {
        for name in fix.eval.programs() {
            let h = header(fix.ck, &mut fix.eval, &name).unwrap_or_else(|e| panic!("{}: {name}: {e}", fix.name));
            compiles(&h);
            seen += 1;
        }
    }
    assert!(seen >= 6, "the legs, the kinds source and the habit tracker");
}

#[test]
fn the_header_is_the_same_every_time() {
    let a = ok(&mut csv());
    let b = ok(&mut csv());
    assert_eq!(a.text, b.text);
}

/// Matches the hand-drawn drafts in shape: the same functions with the same arguments.
#[test]
fn csv_and_habits_declare_the_drafts_functions() {
    let draft = |f: &str| {
        std::fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../scripts/export-draft")
                .join(f),
        )
        .expect("draft")
    };
    for (name, mut fix) in [
        ("csv.h", csv()),
        ("habits.h", Fixture::example("habit-tracker", "habits.bench")),
    ] {
        let h = ok(&mut fix);
        let want = draft(name);
        let mut want_protos = prototypes(&want);
        let mut got = prototypes(&h.text);
        assert!(
            want_protos.len() >= 20,
            "the draft's prototypes were found: {}",
            want_protos.len()
        );
        want_protos.sort();
        got.sort();
        assert_eq!(got, want_protos, "{name}: prototypes differ from the draft's");
    }
}

/// Every prototype of a header, whitespace folded to single spaces, parameter names kept.
fn prototypes(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_comment = false;
    for line in text.lines() {
        let t = line.trim();
        if in_comment {
            in_comment = !t.contains("*/");
            continue;
        }
        if t.starts_with("/*") {
            in_comment = !t.contains("*/");
            continue;
        }
        if t.starts_with('#') || t.is_empty() || t.starts_with("typedef") || t.starts_with('}') {
            continue;
        }
        // a function declaration starts a line at column 0 with a type and a name
        if cur.is_empty() && !line.starts_with(|c: char| c.is_ascii_alphabetic()) {
            continue;
        }
        cur.push(' ');
        cur.push_str(t);
        if t.ends_with(");") {
            out.push(cur.split_whitespace().collect::<Vec<_>>().join(" "));
            cur.clear();
        } else if t.ends_with(';') || t.ends_with('{') {
            cur.clear();
        }
    }
    out
}

/// photo-filter pushes `Decode` and `Encode`: they are requests the host table answers, so the header
/// names them, declares no function for them and carries the golden of the founding example.
#[test]
fn golden_photo_filter_names_its_picture_requests() {
    let h = ok(&mut Fixture::example("photo-filter", "photo.bench"));
    assert!(h.text.contains("Decode"), "the requests are named:\n{}", h.text);
    assert!(h.text.contains("Encode"), "{}", h.text);
    assert!(
        h.text.contains(".refused(.notOffered)"),
        "the header says what a missing codec answers"
    );
    assert!(!h.text.contains("photo_give_decode"), "no function for a request");
    golden("photo", &h);
    compiles(&h);
}

/// A non-game Program that exercises a picture: a thumbnail maker (a file in, a 64-pixel PNG saved). Its header names
/// Decode, Encode and Save, and declares no function for any.
#[test]
fn a_thumbnail_tool_names_its_picture_requests() {
    let h = ok(&mut Fixture::source("thumbnail", crate::pictures::THUMBNAIL));
    assert!(h.text.contains("(Decode, Encode, Save)"), "{}", h.text);
    assert!(h.text.contains("thumb_give_source"), "the file is a give:\n{}", h.text);
    compiles(&h);
}

const NAMES: &str = r#"
enum Mode { off, on }
record Mode_off { z: int = 0 }
record Foo { x: int = 0 }
record foo { x: int = 0 }
record MEMORY_MIN { y: int = 0 }
record trap { w: int = 0 }
record open { w: int = 0 }
record State {
  short: int = 0,
  short_: int = 0,
  double: f64 = 0.0,
  register: bool = false,
  auto: Mode = Mode.off,
  m: Mode_off = Mode_off(),
  a: Foo = Foo(),
  b: foo = foo(),
  c: MEMORY_MIN = MEMORY_MIN(),
  t: trap = trap(),
  o: open = open(),
}
pub builder B { x: int = 0 }
pub language B {
  fn init(p: B) -> State { return State() }
  fn step(st: inout State, p: B, t: Time) { st.short += 1 }
}
pub let b = B()
"#;

/// A Bench name that is a C keyword, and two names that differ only by case, give distinct, stable
/// C names; a name another declaration took moves to `_2`.
#[test]
fn names_are_distinct_and_stable() {
    let h = ok(&mut Fixture::source("names", NAMES));
    let again = ok(&mut Fixture::source("names", NAMES));
    assert_eq!(h.text, again.text, "stable");
    let t = &h.text;
    // the keyword rule, and the collision rule inside one struct, in declaration order
    for want in [
        "int32_t short_;",
        "int32_t short__2;",
        "double double_;",
        "bool register_;",
        "b_Mode auto_;",
    ] {
        assert!(t.contains(want), "{want} in\n{t}");
    }
    // two names that differ only in case stay two names (and the macro is a third)
    assert!(
        t.contains("typedef struct b_Foo {") && t.contains("typedef struct b_foo {"),
        "{t}"
    );
    assert!(
        t.contains("typedef struct b_MEMORY_MIN {") && t.contains("#define B_MEMORY_MIN "),
        "{t}"
    );
    // a record of the Mode enum's constant's name moves; so do records named like a fixed function
    assert!(t.contains("typedef struct b_Mode_off_2 {"), "{t}");
    assert!(
        t.contains("typedef struct b_trap_2 {") && t.contains("typedef struct b_open_2 {"),
        "{t}"
    );
    assert!(t.contains("wb_trap b_trap(const b_run *run);"), "{t}");
    assert!(t.contains("wb_status b_open(void *buffer"), "{t}");
    compiles(&h);
}

#[test]
fn a_port_record_with_a_list_is_refused_by_the_port_name() {
    let src = r#"
record Bag { xs: [int] }
record State { n: int = 0 }
pub builder B { x: int = 0 }
pub language B {
  fn init(p: B) -> State { return State() }
  fn step(st: inout State, p: B, t: Time, fill: [Bag max 1]) { st.n += 1 }
}
pub let b = B()
"#;
    let e = make(&mut Fixture::source("bag", src)).expect_err("refused");
    assert!(e.contains("port `fill`"), "{e}");
}

#[test]
fn the_shared_header_is_the_one_the_stubs_include() {
    assert!(WB_H.contains("THE LIFETIME RULE"));
    assert!(c_dir().join("wb.h").exists());
    assert!(c_dir().join("wb_cli.h").exists());
}

/// Every Program of every example: its header compiles, or it is refused by a name (never a panic, never
/// a header that does not compile). `--nocapture` prints which.
#[test]
fn the_examples_compile_or_are_refused_by_name() {
    let entries = [
        ("chip8", "chip8.bench"),
        ("csv-explorer", "program.bench"),
        ("epidemic", "epidemic.bench"),
        ("fm-synth", "fm-synth.bench"),
        ("grotesk", "grotesk.bench"),
        ("habit-tracker", "habits.bench"),
        ("lens-bench", "lens-bench.bench"),
        ("photo-filter", "photo.bench"),
        ("reaction-diffusion", "reaction.bench"),
    ];
    let (mut made, mut refused) = (0, 0);
    for (dir, entry) in entries {
        let mut fix = Fixture::example(dir, entry);
        for name in fix.eval.programs() {
            match header(fix.ck, &mut fix.eval, &name) {
                Ok(h) => {
                    compiles(&h);
                    made += 1;
                    eprintln!("header  {dir}/{name}");
                }
                Err(e) => {
                    refused += 1;
                    eprintln!("refused {dir}/{name}: {e}");
                    assert!(!e.to_string().is_empty());
                }
            }
        }
    }
    assert!(made >= 4, "headers made: {made}, refused: {refused}");
}

/// A union event input is one give per case; a value input of one number takes `value`; an event output
/// of records has a count and an `_at`; a name's own `///` and a field's range are carried.
#[test]
fn ports_of_every_form() {
    let src = r#"
union Cmd { go(x: f64, label: String), stop }
/// A ping the Program sends.
record Ping {
  /// How many.
  n: int in 0...9 = 0,
}
record State { n: int = 0 }
pub builder B { x: int = 0 }
pub language B {
  fn init(p: B) -> State { return State() }
  fn step(st: inout State, p: B, t: Time, cmd: [Cmd max 2], speed: f64 in 0.0...2.0 = 1.0, pings: inout [Ping max 3]) {
    st.n += 1
  }
}
pub let b = B()
"#;
    let h = ok(&mut Fixture::source("ports", src));
    let t = &h.text;
    for want in [
        "wb_status b_give_cmd_go(b_run *run, double x, const char *label);",
        "wb_status b_give_cmd_stop(b_run *run);",
        "wb_status b_set_speed(b_run *run, double value);",
        "uint32_t b_pings_count(const b_run *run);",
        "b_Ping b_pings_at(const b_run *run, uint32_t i);",
        "/* A ping the Program sends. */",
        "/* How many.\n   * 0 to 9\n   */",
    ] {
        let flat = t.replace("\n                 ", " ");
        assert!(t.contains(want) || flat.contains(want), "{want} in\n{t}");
    }
    compiles(&h);
}

/// A `///` on an enum member or a union case reaches the header, on the constant that names it;
/// a member of an enum the header never emits (nothing uses it) is simply not emitted, doc and all.
/// A union the header emits is one in the state or an output: an event input's union becomes one
/// give per case, with no typedef of its own.
#[test]
fn member_and_case_docs_reach_the_header() {
    let src = r#"
enum Mode {
  /// Off: nothing moves.
  off,
  low
}
union Cmd {
  /// Go somewhere.
  go(x: f64),
  /// Stop here.
  stop
}
enum Unused {
  /// Never emitted: nothing uses this enum.
  x
}
union Ping {
  /// Never written: an event input's union becomes gives, with no typedef.
  here,
  there
}
record State { n: int = 0, cmd: Cmd = .stop }
pub builder B { x: int = 0 }
pub language B {
  fn init(p: B) -> State { return State() }
  fn step(st: inout State, p: B, t: Time, mode: Mode, pings: [Ping max 2]) {
    st.n += 1
  }
}
pub let b = B()
"#;
    let h = ok(&mut Fixture::source("docs", src));
    let t = &h.text;
    for want in [
        "Off: nothing moves.",
        "Go somewhere.",
        "Stop here.",
        "Mode_off",
        "Mode_low",
        "Cmd_go",
        "Cmd_stop",
    ] {
        assert!(t.contains(want), "{want} in\n{t}");
    }
    assert!(
        !t.contains("Unused") && !t.contains("Never emitted"),
        "an enum nothing uses is not emitted, doc and all:\n{t}"
    );
    assert!(
        !t.contains("Never written"),
        "an event input's union has no typedef, so a case's /// is not written:\n{t}"
    );
    compiles(&h);
}

/// A `.file` Control's accept list reaches the header, so a caller learns from it which files the give takes.
#[test]
fn a_file_port_names_what_it_accepts() {
    let h = ok(&mut csv());
    let at = h.text.find("csv_give_source").expect("the give");
    let comment = &h.text[..at];
    let comment = &comment[comment.rfind("/* source:").expect("the port's comment")..];
    assert!(comment.contains("`.csv`, `text/csv`"), "{comment}");
    assert!(comment.contains("WB_REFUSED"), "{comment}");
    let habits = ok(&mut Fixture::example("habit-tracker", "habits.bench"));
    assert!(
        !habits.text.contains("takes only a file"),
        "a Program with no file port says nothing of one"
    );
}

/// A give that takes a file says the host's blob caps, which refuse it whatever the Program would take
/// (`[host.blob-cap]`), and wb.h's `WB_REFUSED` names them; a give with no file says nothing of them.
#[test]
fn a_file_give_names_the_blob_caps() {
    let h = ok(&mut csv());
    let at = h.text.find("csv_give_source").expect("the give");
    let comment = &h.text[..at];
    let comment = &comment[comment.rfind("/* source:").expect("the port's comment")..];
    assert!(comment.contains("134217728 bytes (128 MiB)"), "{comment}");
    assert!(comment.contains("268435456 bytes (256 MiB)"), "{comment}");
    assert_eq!(h.text.matches("128 MiB").count(), 1, "only the file's give");
    let habits = ok(&mut Fixture::example("habit-tracker", "habits.bench"));
    assert!(!habits.text.contains("128 MiB"), "no file give, no cap");
    let refused = &WB_H[WB_H.find("WB_REFUSED,").expect("the status")..];
    let refused = &refused[..refused.find("WB_NOT_KEPT,").expect("the next")];
    assert!(refused.contains("128 MiB"), "{refused}");
}

/// The README says what the built program is called, and that it is the Program's name.
#[test]
fn the_readme_names_the_built_program() {
    let mut fix = csv();
    let folder = bench_export::export::export_c(
        fix.ck,
        &mut fix.eval,
        bench_export::export::Target::Program("csv"),
        bench_c::Budgets::Keep,
    )
    .expect("export");
    let readme = String::from_utf8(
        folder
            .files
            .iter()
            .find(|(n, _)| n == "README")
            .expect("README")
            .1
            .clone(),
    )
    .expect("utf-8");
    assert!(
        readme.contains("The `-o csv` below names the built program after the Program"),
        "{readme}"
    );
}
