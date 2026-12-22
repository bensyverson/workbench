//! The set a checked Program uses is found by use, never declared (`[host.by-use]`).

use bench_check::{Checked, DeclRef, FileId, LanguageInfo, MemorySources, check};
use wb_host::{Capability, CapabilitySet, DEFS, Def, Kind, Offered, uses_of_language, uses_of_program, uses_with};

const NONE: &str = "bench 1
record State { n: int }
pub builder Counter { step: int in 1...5 = 1 }
pub language Counter {
  fn init(p: Counter) -> State { return State(n: 0) }
  fn step(st: inout State, p: Counter) { st.n += p.step }
}
pub let counter = Counter()
";

const CLOCK: &str = "bench 1
use host { WallTime }
record State { n: int }
pub builder Day { step: int in 1...5 = 1 }
pub language Day {
  fn init(p: Day) -> State { return State(n: 0) }
  fn step(st: inout State, p: Day, w: WallTime = WallTime(epochMs: 0, offsetMinutes: 0)) { st.n += p.step }
}
pub let day = Day()
";

const PKG_A: &str = "bench 1
record State { n: int }
export builder A { step: int in 1...5 = 1 }
pub language A {
  fn init(p: A) -> State { return State(n: 0) }
  fn step(st: inout State, p: A, tick: [State max 1]) { st.n += p.step }
}
";

const PKG_B: &str = "bench 1
record State { n: int }
export builder B { step: int in 1...5 = 1 }
pub language B {
  fn init(p: B) -> State { return State(n: 0) }
  fn step(st: inout State, p: B, tock: [State max 1]) { st.n += p.step }
}
";

const TWO: &str = "bench 1
use pa { A }
use pb { B }
let a = A()
let b = B()
";

fn checked(text: &str) -> Checked {
    let c = check("a.bench", text, &MemorySources::new());
    assert!(c.ok(), "{:?}", c.diagnostics);
    c
}

fn let_named(c: &Checked, name: &str) -> DeclRef {
    (0..c.file(FileId(0)).decls.len() as u32)
        .map(|index| DeclRef { file: FileId(0), index })
        .find(|d| c.decl_name(*d) == Some(name))
        .expect("the let")
}

#[test]
fn a_program_that_uses_nothing_has_an_empty_set() {
    let c = checked(NONE);
    let set = uses_of_language(&c, &c.languages[0]);
    assert!(set.is_empty());
    assert_eq!(set.uses_line(), "uses: none");
}

const KEPT: &str = "bench 1
record State { persist n: int = 0, m: int = 0 }
pub builder Count { step: int in 1...5 = 1 }
pub language Count {
  fn init(p: Count) -> State { return State() }
  fn step(st: inout State, p: Count) { st.n += p.step }
}
pub let count = Count()
";

#[test]
fn a_persist_field_of_the_state_is_the_store_capability() {
    let c = checked(KEPT);
    let set = uses_of_language(&c, &c.languages[0]);
    assert!(set.contains(Capability::Store));
    assert_eq!(set.uses_line(), "uses: host.store");
    // a state with no kept field uses no store
    let c = checked(NONE);
    assert!(!uses_of_language(&c, &c.languages[0]).contains(Capability::Store));
}

#[test]
fn a_walltime_parameter_of_step_is_the_date_capability() {
    let c = checked(CLOCK);
    let set = uses_of_language(&c, &c.languages[0]);
    assert!(set.contains(Capability::Date));
    assert_eq!(set.uses_line(), "uses: host.date");
}

#[test]
fn a_program_let_gives_its_languages_set() {
    let c = checked(CLOCK);
    assert_eq!(uses_of_program(&c, let_named(&c, "day")).uses_line(), "uses: host.date");
    let plain = checked(NONE);
    assert!(uses_of_program(&plain, let_named(&plain, "counter")).is_empty());
}

#[test]
fn a_set_is_the_union_and_prints_in_table_order() {
    let mut a = CapabilitySet::new();
    a.insert(Capability::FileSave);
    let mut b = CapabilitySet::new();
    b.insert(Capability::Date);
    b.insert(Capability::FileSave);
    a.extend(&b);
    assert_eq!(a.uses_line(), "uses: host.date, host.file.save");
}

fn always(_: &Checked, _: &LanguageInfo) -> bool {
    true
}

fn row(cap: Capability, find: fn(&Checked, &LanguageInfo) -> bool) -> Def {
    Def {
        cap,
        kind: Kind::Input,
        offered: Offered::EVERYWHERE,
        live: true,
        artifact: &[],
        without: "",
        headless_default: "",
        find,
    }
}

#[test]
fn another_table_finds_by_its_own_finders() {
    let c = checked(NONE);
    let table = [row(Capability::Store, always)];
    assert_eq!(uses_with(&table, &c, &c.languages[0]).uses_line(), "uses: host.store");
    assert!(uses_with(&DEFS, &c, &c.languages[0]).is_empty());
}

fn has_port(lang: &LanguageInfo, name: &str) -> bool {
    lang.hooks
        .iter()
        .any(|h| h.name == "step" && h.sig.params.iter().any(|p| p.name == name))
}
fn uses_tick(_: &Checked, l: &LanguageInfo) -> bool {
    has_port(l, "tick")
}
fn uses_tock(_: &Checked, l: &LanguageInfo) -> bool {
    has_port(l, "tock")
}

#[test]
fn a_workbench_set_is_the_union_of_its_parts_each_using_a_different_capability() {
    let sources = MemorySources::new().with_package("pa", PKG_A).with_package("pb", PKG_B);
    let c = check("w.bench", TWO, &sources);
    assert!(c.ok(), "{:?}", c.diagnostics);
    let table = [row(Capability::FilePick, uses_tick), row(Capability::Store, uses_tock)];
    let of = |names: &[&str]| wb_host::uses_of_parts_with(&table, &c, names.iter().copied());
    assert_eq!(of(&["a"]).uses_line(), "uses: host.file.pick");
    assert_eq!(of(&["b"]).uses_line(), "uses: host.store");
    assert_eq!(of(&["a", "b"]).uses_line(), "uses: host.file.pick, host.store");
    assert!(of(&["nope"]).is_empty(), "a name no let holds adds nothing");
}

// ---- review probes (revh87) ----

const PKG_CLOCK: &str = "bench 1
use host { WallTime }
record State { n: int }
export builder Day { step: int in 1...5 = 1 }
pub language Day {
  fn init(p: Day) -> State { return State(n: 0) }
  fn step(st: inout State, p: Day, w: WallTime = WallTime(epochMs: 0, offsetMinutes: 0)) { st.n += p.step }
}
export let prog = Day()
";

#[test]
fn a_part_held_as_a_package_program_finds_the_packages_clock() {
    let sources = MemorySources::new().with_package("pc", PKG_CLOCK);
    let c = check("w.bench", "bench 1\nuse pc\nlet a = pc.prog\n", &sources);
    assert!(c.ok(), "{:?}", c.diagnostics);
    assert_eq!(wb_host::uses_of_entry(&c).uses_line(), "uses: host.date");
    assert_eq!(wb_host::uses_of_parts(&c, ["a"]).uses_line(), "uses: host.date");
}

#[test]
fn a_walltime_alias_or_two_hooks_in_a_helper_cannot_hide_it() {
    // WallTime only enters through `step`'s parameter; a Program that passes it on to a helper still has the parameter
    let text = "bench 1
use host { WallTime }
record State { n: int }
fn bump(w: WallTime) -> int { return 1 }
pub builder Day { step: int in 1...5 = 1 }
pub language Day {
  fn init(p: Day) -> State { return State(n: 0) }
  fn step(st: inout State, p: Day, w: WallTime = WallTime(epochMs: 0, offsetMinutes: 0)) { st.n += bump(w) }
}
pub let day = Day()
";
    let c = checked(text);
    assert_eq!(uses_of_language(&c, &c.languages[0]).uses_line(), "uses: host.date");
}

const PICKER: &str = "bench 1
use host { File }
record State { n: int }
pub builder Reader { step: int in 1...5 = 1 }
pub language Reader {
  fn init(p: Reader) -> State { return State(n: 0) }
  fn step(st: inout State, p: Reader, rom: [File max 1]) { st.n += rom.count }
}
pub let reader = Reader()
";

#[test]
fn a_file_input_of_step_is_the_file_pick_capability() {
    let c = checked(PICKER);
    let set = uses_of_language(&c, &c.languages[0]);
    assert!(set.contains(Capability::FilePick));
    assert_eq!(set.uses_line(), "uses: host.file.pick");
}

#[test]
fn a_program_with_another_records_input_does_not_use_the_file_pick() {
    let c = checked(&PICKER.replace("use host { File }\n", "record File { n: int }\n"));
    assert!(!uses_of_language(&c, &c.languages[0]).contains(Capability::FilePick));
}

const SAVER: &str = "bench 1
use host { Save, Saved }
record State { n: int }
pub builder Report { step: int in 1...5 = 1 }
pub language Report {
  fn init(p: Report) -> State { return State(n: 0) }
  fn step(st: inout State, p: Report, asks: inout [Save max 1], answers: [Saved max 1]) { st.n += answers.count }
}
pub let report = Report()
";

#[test]
fn an_event_output_of_save_is_the_file_save_capability() {
    let c = checked(SAVER);
    assert_eq!(
        uses_of_language(&c, &c.languages[0]).uses_line(),
        "uses: host.file.save"
    );
}

#[test]
fn an_event_output_of_another_record_does_not_save() {
    let text = SAVER
        .replace("use host { Save, Saved }\n", "record Save { n: int }\n")
        .replace(", answers: [Saved max 1]", "")
        .replace("answers.count", "1");
    let c = checked(&text);
    assert_eq!(uses_of_language(&c, &c.languages[0]).uses_line(), "uses: none");
}

const PICTURES: &str = "bench 1
use host { Blob, Decode, Decoded }
record State { n: int }
pub builder Photo { step: int in 1...5 = 1 }
pub language Photo {
  fn init(p: Photo) -> State { return State(n: 0) }
  fn step(st: inout State, p: Photo, opens: inout [Decode max 1], opened: [Decoded max 1]) { st.n += opened.count }
}
pub let photo = Photo()
";

#[test]
fn a_decode_or_encode_output_uses_the_picture_codecs() {
    let c = checked(PICTURES);
    let set = uses_of_language(&c, &c.languages[0]);
    assert_eq!(set.uses_line(), "uses: host.image");
}
