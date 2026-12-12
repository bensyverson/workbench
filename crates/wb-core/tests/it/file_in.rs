//! A person's file arriving in the page's run worker (bench/HOST.md `[host.file-control]`, `[host.gestures]`): the
//! page hands over the files of one pick or drop, the Control's rules take or refuse them together, and what the page
//! shows says which. A CSV explorer's Program and a workbench of one part, not a founding example.

use wb_abi::schema::job_kind;
use wb_abi::{Patch, Request, RunFile, RunJob};
use wb_core::files::GivenFile;
use wb_core::session_run::SessionRun;
use wb_ui::dom::DomNode;

const SHEET: &str = "bench 1
use host { File, asText }
use view { Node, View, el, text, pick, drop }

record State { rows: int, name: String, files: int }
pub builder Sheet { x: int = 0 }
pub language Sheet {
  fn init(p: Sheet) -> State { return State(rows: 0, name: \"\", files: 0) }
  fn step(st: inout State, p: Sheet, csv: [File max 4]) {
    for f in csv {
      st.files += 1
      st.name = f.name
      st.rows = 0
      for c in (f.blob.asText() ?? \"\").chars { if c == '\\n' { st.rows += 1 } }
    }
  }
}
pub let sheet = Sheet()

pub ui Sheet {
  control csv = .file(accept: [\".csv\"])
  /// Table
  fn table(st: State, p: Sheet, v: View) -> Node {
    return el(.div, .(on: pick(csv), drop: drop(csv)), [text(\"{st.name} {st.rows}\")])
  }
}
";

fn job(name: &str, text: &str, files: Vec<RunFile>) -> RunJob {
    RunJob {
        job: 1,
        name: name.into(),
        text: text.into(),
        step: 1,
        kind: job_kind::TEXT,
        files,
        ..RunJob::default()
    }
}

fn open() -> SessionRun {
    let mut s = SessionRun::new();
    s.take(&job("sheet.bench", SHEET, Vec::new()), None);
    s.show_frame(0);
    s
}

fn given(name: &str, bytes: &[u8]) -> GivenFile {
    GivenFile {
        name: name.into(),
        media: String::new(),
        bytes: bytes.to_vec(),
    }
}

fn state(s: &SessionRun, field: &str) -> String {
    let st = s.live().expect("a run").state_json();
    match st.get(field) {
        Some(wb_base::Value::String(t)) => t.clone(),
        Some(v) => wb_base::canonical(v),
        None => panic!("no `{field}` in {st:?}"),
    }
}

/// The first node carrying attribute `name` with `value` in view `i`.
fn node_with(dom: &DomNode, name: &str, value: &str) -> Option<u32> {
    if dom.attrs.get(name).is_some_and(|v| v == value) {
        return Some(dom.id);
    }
    dom.kids.iter().find_map(|k| node_with(k, name, value))
}

/// The drop target of `csv` in the generated form (`generated`) or the view.
fn target(s: &SessionRun, generated: bool) -> u32 {
    let live = s.live().expect("a run");
    let i = live
        .views()
        .iter()
        .position(|v| v.generated == generated)
        .expect("a view");
    node_with(live.view_dom(i).expect("drawn"), "data-wb-drop", "csv").expect("a drop target")
}

fn form_markup(s: &SessionRun) -> String {
    let live = s.live().expect("a run");
    let i = live.views().iter().position(|v| v.generated).expect("the form");
    live.view_dom(i).expect("drawn").markup()
}

fn says(f: &wb_abi::Frame) -> Vec<&str> {
    f.requests
        .iter()
        .filter_map(|r| match r {
            Request::Say { text } => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

#[test]
fn a_dropped_file_is_played_and_the_form_names_it() {
    let mut s = open();
    let node = target(&s, false);
    let (f, why) = s.give_files(node, "csv", vec![given("sales.csv", b"a\nb\n")]);
    assert_eq!(why, None);
    assert_eq!(state(&s, "name"), "sales.csv");
    assert_eq!(state(&s, "rows"), "2");
    assert!(form_markup(&s).contains("sales.csv"), "{}", form_markup(&s));
    assert!(says(&f).is_empty());
    assert!(
        f.requests.iter().any(|r| matches!(r, Request::Log { .. })),
        "the editor core hears of the input: {:?}",
        f.requests
    );
    assert!(!f.patches.is_empty(), "the views are drawn again");
}

#[test]
fn a_file_the_accept_list_refuses_plays_nothing_and_says_why() {
    let mut s = open();
    let node = target(&s, false);
    let (f, why) = s.give_files(node, "csv", vec![given("photo.png", b"x")]);
    let why = why.expect("refused");
    assert!(why.contains("photo.png") && why.contains(".csv"), "{why}");
    assert_eq!(state(&s, "files"), "0");
    assert_eq!(says(&f), [why.as_str()], "a drop on a view says why over the page");
    assert!(form_markup(&s).contains(&why), "and beside the Control");
    // the next file taken clears the note
    assert_eq!(s.give_files(node, "csv", vec![given("a.csv", b"1\n")]).1, None);
    assert!(!form_markup(&s).contains("wb-refused"));
}

#[test]
fn a_refusal_on_the_forms_own_row_is_said_beside_it_only() {
    let mut s = open();
    let node = target(&s, true);
    let (f, why) = s.give_files(node, "csv", vec![given("a.csv", b""), given("b.csv", b"")]);
    let why = why.expect("refused");
    assert!(why.contains("one file"), "{why}");
    assert!(says(&f).is_empty(), "{:?}", f.requests);
    assert!(
        f.patches
            .iter()
            .any(|p| matches!(p, Patch::Create { .. } | Patch::Text { .. }))
    );
}

#[test]
fn staged_files_are_given_together_and_only_once() {
    let mut s = open();
    let node = target(&s, false);
    s.add_file("one.csv", "text/csv", b"1\n".to_vec());
    s.files_frame(node, "csv").expect("a run");
    assert_eq!(state(&s, "files"), "1");
    s.files_frame(node, "csv");
    assert_eq!(state(&s, "files"), "1", "nothing left to give");
}

const TALLY: &str = "bench 1
use host { File }
use view { Node, View, el, text, drop }

record State { files: int, bytes: i64 }
export builder Tally { x: int = 0 }
pub language Tally {
  fn clock(p: Tally) -> Clock { return .demand }
  fn init(p: Tally) -> State { return State(files: 0, bytes: 0) }
  fn step(st: inout State, p: Tally, inbox: [File max 4]) {
    for f in inbox { st.files += 1
      st.bytes += f.blob.size }
  }
}

pub ui Tally {
  control inbox = .file(multiple: true)
  /// Board
  fn board(st: State, p: Tally, v: View) -> Node {
    return el(.div, .(drop: drop(inbox)), [text(\"{st.files} files\")])
  }
}
";

const ENTRY: &str = "bench 1
use workbench { Workbench }
use tally { Tally }
let one = Tally()
pub let w = Workbench()
  .part(one)
  .show(.row(items: [(1, one.view.board), (1, .controls)]))
";

#[test]
fn a_workbench_parts_file_control_takes_files_from_its_view_and_the_form() {
    let files = vec![RunFile {
        pkg: 0,
        path: "tally/tally.bench".into(),
        bytes: TALLY.into(),
    }];
    let mut s = SessionRun::new();
    s.take(&job("w.bench", ENTRY, files), None);
    s.show_frame(0);
    let bench = s.bench().expect("a workbench");
    let form = node_with(bench.controls_dom().expect("the form"), "data-wb-drop", "one.inbox").expect("a row");
    // the view's element names the part's own Control; the page names it `<part>.<control>`
    let view = bench
        .file_nodes()
        .into_iter()
        .find(|(_, name)| name == "inbox")
        .expect("a target")
        .0;
    let (f, why) = s.give_files(view, "inbox", vec![given("a.txt", b"ab"), given("b.txt", b"c")]);
    assert_eq!(why, None);
    assert!(!f.patches.is_empty());
    assert_eq!(s.give_files(form, "one.inbox", vec![given("c.txt", b"def")]).1, None);
    let state = s.bench().expect("a workbench").part_state_json("one").expect("a part");
    assert_eq!(wb_base::canonical(&state), r#"{"bytes":"6","files":3}"#);
}

fn open_workbench(entry: &str) -> SessionRun {
    let files = vec![RunFile {
        pkg: 0,
        path: "tally/tally.bench".into(),
        bytes: TALLY.into(),
    }];
    let mut s = SessionRun::new();
    s.take(&job("w.bench", entry, files), None);
    s.show_frame(0);
    s
}

#[test]
fn a_workbench_record_stores_the_files_its_log_names() {
    let mut s = open_workbench(ENTRY);
    assert_eq!(s.give_files(0, "one.inbox", vec![given("a.txt", b"stored")]).1, None);
    let record = s.bench().expect("a workbench").record().to_json();
    let blob = record.get("blobs").and_then(|b| b.get(&wb_base::sha256_hex(b"stored")));
    assert!(blob.is_some(), "a replay elsewhere holds no blob: {record:?}");
}

const TWO: &str = "bench 1
use workbench { Workbench }
use tally { Tally }
let a = Tally()
let b = Tally()
pub let w = Workbench()
  .part(a)
  .part(b)
  .hide(a.in.inbox)
  .wire(from: page.out.inbox, to: b.in.inbox)
  .show(.row(items: [(1, a.view.board), (1, b.view.board), (1, .controls)]))
";

#[test]
fn a_drop_on_a_part_whose_control_is_hidden_plays_into_no_other_part() {
    let mut s = open_workbench(TWO);
    // the first part's view comes first
    let node = s.bench().expect("a workbench").file_nodes()[0].0;
    let (_, why) = s.give_files(node, "inbox", vec![given("a.txt", b"x")]);
    assert!(why.is_some(), "`a`'s Control is hidden");
    let state = s.bench().expect("a workbench").part_state_json("b").expect("a part");
    assert_eq!(wb_base::canonical(&state), r#"{"bytes":"0","files":0}"#);
}

/// The person's story end to end on a single Program: pick a file, then edit the text. A demand Program runs `init` on
/// the edit, and the file survives when the Program marks what holds it `keep` (`[host.keep]`); `SHEET` marks nothing, so
/// this edit of it does, as a person's Program would
/// ([the finding](../../../../project/2026-12-10-demand-file-lost-on-edit.md)).
#[test]
fn a_picked_file_survives_an_edit_of_the_text() {
    let kept = SHEET.replace("name: String, files: int", "keep name: String, files: int");
    let mut s = open_text(&kept);
    pick_sales(&mut s);
    edit(&mut s, &kept.replace("x: int = 0", "x: int = 1"));
    assert_eq!(state(&s, "name"), "sales.csv", "the edit kept the picked file's name");
    assert_eq!(state(&s, "files"), "0", "init ran: the unmarked fields are its own");
    assert!(form_markup(&s).contains("sales.csv"), "the form still names it");
}

fn open_text(text: &str) -> SessionRun {
    let mut s = SessionRun::new();
    s.take(&job("sheet.bench", text, Vec::new()), None);
    s.show_frame(0);
    s
}

fn pick_sales(s: &mut SessionRun) {
    let node = target(s, false);
    assert_eq!(s.give_files(node, "csv", vec![given("sales.csv", b"a\nb\n")]).1, None);
    assert!(form_markup(s).contains("sales.csv"));
}

fn edit(s: &mut SessionRun, text: &str) {
    s.live_mut().expect("a run").retext(text).expect("the edit lands");
}

#[test]
fn without_keep_the_form_stops_naming_the_file_the_edit_dropped() {
    let mut s = open();
    pick_sales(&mut s);
    edit(&mut s, &SHEET.replace("x: int = 0", "x: int = 1"));
    assert_eq!(state(&s, "name"), "");
    assert!(!form_markup(&s).contains("sales.csv"), "{}", form_markup(&s));
}

#[test]
fn a_state_that_holds_only_the_bytes_still_names_the_file() {
    let held = SHEET
        .replace("use host { File, asText }", "use host { File, Blob, asText }")
        .replace("name: String, files: int", "name: String, files: int, keep blob: Blob?")
        .replace("name: \"\", files: 0", "name: \"\", files: 0, blob: none")
        .replace("st.name = f.name", "st.blob = f.blob");
    let mut s = open_text(&held);
    pick_sales(&mut s);
    edit(&mut s, &held.replace("x: int = 0", "x: int = 1"));
    assert!(form_markup(&s).contains("sales.csv"), "{}", form_markup(&s));
}

#[test]
fn a_tick_state_kept_whole_leaves_the_forms_name_as_it_was() {
    // nothing of the file is in this state
    let tick = SHEET.replace("st.name = f.name", "st.rows += 0").replace(
        "  fn init",
        "  fn clock(p: Sheet) -> Clock { return .tick(seconds: 0.25) }\n  fn init",
    );
    let mut s = open_text(&tick);
    pick_sales(&mut s);
    edit(&mut s, &tick.replace("x: int = 0", "x: int = 1"));
    assert!(form_markup(&s).contains("sales.csv"), "{}", form_markup(&s));
}

/// A CSV explorer on a demand clock: what it read is derived in the view from the kept file, so an edit of its chart
/// code shows at once and the file is still the one picked.
const EXPLORER: &str = "bench 1
use host { File, asText }
use view { Node, View, el, text, pick, drop }

record State { keep source: [File max 1] = [] }
pub builder Csv { x: int = 0 }
pub language Csv {
  fn clock(p: Csv) -> Clock { return .demand }
  fn init(p: Csv) -> State { return State() }
  fn step(st: inout State, p: Csv, csv: [File last 1]) {
    for f in csv { st.source = [f] }
  }
}
pub let sheet = Csv()

pub ui Csv {
  control csv = .file(accept: [\".csv\"])
  /// Chart
  fn chart(st: State, p: Csv, v: View) -> Node {
    var lines = 0
    for f in st.source {
      lines = (f.blob.asText() ?? \"\").split(\"\\n\").count - 1
    }
    return el(.div, .(drop: drop(csv)), [text(\"bars {lines}\")])
  }
}
";

fn chart_markup(s: &SessionRun) -> String {
    let live = s.live().expect("a run");
    let i = live.views().iter().position(|v| !v.generated).expect("the chart");
    live.view_dom(i).expect("drawn").markup()
}

#[test]
fn a_csv_explorer_keeps_its_picked_file_through_an_edit_of_its_chart_code() {
    let mut s = open_text(EXPLORER);
    pick_sales(&mut s);
    assert!(chart_markup(&s).contains("bars 2"), "{}", chart_markup(&s));
    edit(&mut s, &EXPLORER.replace("bars {lines}", "rows {lines}"));
    assert!(chart_markup(&s).contains("rows 2"), "{}", chart_markup(&s));
    assert!(form_markup(&s).contains("sales.csv"), "{}", form_markup(&s));
}

#[test]
fn a_workbench_part_names_its_file_only_while_its_state_holds_it() {
    let named = TALLY
        .replace(
            "record State { files: int, bytes: i64 }",
            "record State { files: int, bytes: i64, last: String }",
        )
        .replace("State(files: 0, bytes: 0)", "State(files: 0, bytes: 0, last: \"\")")
        .replace(
            "st.bytes += f.blob.size",
            "st.bytes += f.blob.size\n      st.last = f.name",
        );
    let kept = named.replace("last: String }", "keep last: String }");
    for (text, survives) in [(named, false), (kept, true)] {
        let files = |t: &str| {
            vec![RunFile {
                pkg: 0,
                path: "tally/tally.bench".into(),
                bytes: t.into(),
            }]
        };
        let mut s = SessionRun::new();
        s.take(&job("w.bench", ENTRY, files(&text)), None);
        s.show_frame(0);
        let bench = s.bench().expect("a workbench");
        let form = node_with(bench.controls_dom().expect("the form"), "data-wb-drop", "one.inbox").expect("a row");
        assert_eq!(s.give_files(form, "one.inbox", vec![given("c.txt", b"def")]).1, None);
        let markup = |s: &SessionRun| {
            s.bench()
                .expect("a workbench")
                .controls_dom()
                .expect("the form")
                .markup()
        };
        assert!(markup(&s).contains("c.txt"), "{}", markup(&s));
        let edited = text
            .replace("fn board", "fn  board")
            .replace("{st.files} files", "{st.files} in");
        s.bench_mut()
            .expect("a workbench")
            .retext_files(ENTRY, &files(&edited.replace("bytes: 0", "bytes: 1")))
            .expect("the edit lands");
        let state = s.bench().expect("a workbench").part_state_json("one").expect("a part");
        assert_eq!(state.get("files").map(wb_base::canonical), Some("0".into()), "init ran");
        assert_eq!(markup(&s).contains("c.txt"), survives, "{survives}: {}", markup(&s));
    }
}

/// A file of `n` zero bytes. The allocation is lazily zeroed and a refusal never reads it, so a cap-sized file is cheap.
fn zeros(name: &str, n: u64) -> GivenFile {
    GivenFile {
        name: name.into(),
        media: String::new(),
        bytes: vec![0; n as usize],
    }
}

#[test]
fn a_file_one_byte_over_the_blob_cap_plays_nothing_and_names_its_size_and_the_cap() {
    let mut s = open();
    let node = target(&s, false);
    let over = wb_run::blobs::MAX_BLOB_BYTES + 1;
    let (_, why) = s.give_files(node, "csv", vec![zeros("big.csv", over)]);
    let why = why.expect("refused");
    assert!(
        why.starts_with("N028") && why.contains(&over.to_string()) && why.contains(&(over - 1).to_string()),
        "{why}"
    );
    assert_eq!(state(&s, "files"), "0", "nothing was played");
    assert!(
        form_markup(&s).contains("N028"),
        "the form says why: {}",
        form_markup(&s)
    );
}

#[test]
fn a_zero_byte_file_is_played() {
    let mut s = open();
    let node = target(&s, false);
    let (_, why) = s.give_files(node, "csv", vec![given("empty.csv", b"")]);
    assert_eq!(why, None);
    assert_eq!(state(&s, "files"), "1");
}
