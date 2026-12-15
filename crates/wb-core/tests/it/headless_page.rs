//! The headless page (leaf E01FCf): both cores in one process on a virtual clock, driven by wb-verbs commands. It serves a
//! plain Program, the FM synth (an audio clock) and Lens Bench (a workbench file), as `wb run` will.

use bench_check::{MemorySources, SourceProvider};
use std::path::{Path, PathBuf};
use wb_commands::{Host, run_cli};
use wb_core::headless::{Batch, Page, Row, Status, batch_json, batch_text};
use wb_core::texts::{Doc, Open, PackageDoc};

fn examples() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples")
}

/// The test fixtures (`crates/fixtures`), which the gallery's stand-ins used to live under `examples/`.
fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../crates/fixtures")
}

/// An example's entry and every file of each package beside it, as a bundled page carries them.
pub(super) fn example(dir: &str, entry: &str) -> Open {
    open_dir(&examples().join(dir), entry)
}

/// The same for a folder of the test fixtures.
pub(super) fn fixture(dir: &str, entry: &str) -> Open {
    open_dir(&fixtures().join(dir), entry)
}

/// The same for any folder with an entry and a `packages/` folder.
pub(super) fn open_dir(root: &Path, entry: &str) -> Open {
    let text = std::fs::read_to_string(root.join(entry)).expect("the entry");
    let mut packages = Vec::new();
    let mut labels: Vec<_> = std::fs::read_dir(root.join("packages"))
        .map(|d| d.map(|e| e.expect("entry").path()).collect())
        .unwrap_or_default();
    labels.sort();
    for p in labels {
        let mut files: Vec<_> = std::fs::read_dir(&p)
            .expect("a package")
            .map(|e| e.expect("entry").path())
            .filter(|f| f.is_file())
            .collect();
        files.sort();
        packages.push(PackageDoc {
            label: p.file_name().unwrap().to_string_lossy().into_owned(),
            files: files
                .iter()
                .map(|f| Doc {
                    path: f.file_name().unwrap().to_string_lossy().into_owned(),
                    bytes: std::fs::read(f).expect("a file"),
                })
                .collect(),
        });
    }
    Open {
        book: Vec::new(),
        program: Some((entry.to_owned(), text)),
        packages,
    }
}

pub(super) fn program(text: &str) -> Open {
    Open {
        book: Vec::new(),
        program: Some(("main.bench".into(), text.into())),
        packages: Vec::new(),
    }
}

/// A tick Program with a view and a `text` hook: the plain case.
const COUNTER: &str = "bench 1\n\
use view { View, rect }\n\
type Lang = { clock: fn(Param) -> Clock, init: fn(Param) -> int, step: fn(int, Param, Time) -> int, text: fn(int, Param) -> str, ui: Ui }\n";

fn counter_text() -> String {
    std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/it/headless_counter.bench"))
        .expect("the counter fixture")
}

/// The `text` rows of a batch, as `(part, line)`.
fn text_rows(b: &Batch) -> Vec<(String, String)> {
    b.blocks
        .iter()
        .flat_map(|bl| bl.rows.iter())
        .filter_map(|r| match r {
            Row::Text { part, line } => Some((part.clone(), line.clone())),
            _ => None,
        })
        .collect()
}

fn at_rows(b: &Batch) -> Vec<f64> {
    b.blocks
        .iter()
        .flat_map(|bl| bl.rows.iter())
        .filter_map(|r| match r {
            Row::At(t) => Some(*t),
            _ => None,
        })
        .collect()
}

/// A host for `wb play` / `wb bench play` over an example folder.
struct Disk {
    root: PathBuf,
    sources: MemorySources,
    /// A file the test made (a log), served by name.
    extra: Option<(String, String)>,
}

impl Disk {
    fn of(dir: &str, open: &Open) -> Disk {
        let mut sources = MemorySources::new();
        for p in &open.packages {
            let files: Vec<(String, String)> = p
                .files
                .iter()
                .map(|d| (d.path.clone(), String::from_utf8_lossy(&d.bytes).into_owned()))
                .filter(|(n, _)| n.ends_with(".bench"))
                .collect();
            let list: Vec<(&str, &str)> = files.iter().map(|(n, t)| (n.as_str(), t.as_str())).collect();
            sources = sources.with_package_files(&p.label, &list);
        }
        Disk {
            root: examples().join(dir),
            sources,
            extra: None,
        }
    }
}

impl SourceProvider for Disk {
    fn file(&self, path: &str) -> Option<String> {
        std::fs::read_to_string(self.root.join(path)).ok()
    }
    fn package(&self, name: &str) -> Option<String> {
        self.sources.package(name)
    }
    fn package_paths(&self, name: &str) -> Option<Vec<String>> {
        self.sources.package_paths(name)
    }
    fn package_file(&self, name: &str, path: &str) -> Option<String> {
        self.sources.package_file(name, path)
    }
}

impl Host for Disk {
    fn read_entry(&self, path: &str) -> Result<String, String> {
        if let Some((name, text)) = &self.extra
            && name == path
        {
            return Ok(text.clone());
        }
        std::fs::read_to_string(self.root.join(path)).map_err(|e| e.to_string())
    }
    fn read_bytes(&self, path: &str) -> Result<Vec<u8>, String> {
        self.read_entry(path).map(String::into_bytes)
    }
    fn write_file(&self, _path: &str, _bytes: &[u8]) -> Result<(), String> {
        Err("no files".into())
    }
}

/// The text hook lines `wb play` (or `wb bench play`) prints at `until`, by part (a Program's single part is `""`).
fn played_text(host: &Disk, args: &[&str], at_init: bool) -> Vec<(String, String)> {
    let args: Vec<String> = args.iter().map(|s| (*s).to_owned()).collect();
    let out = run_cli(&args, host);
    assert_eq!(out.stderr, "", "{}", out.stdout);
    let doc = wb_base::parse(&out.stdout).expect("JSON");
    let mut rows = Vec::new();
    let lines = |v: &wb_base::Value| v.get("text").and_then(|t| t.as_str()).unwrap_or("").to_owned();
    // `wb play`: the last instant's parts, else init's; `wb bench play`: the last step, else init
    let last = |key: &str| doc.get(key).and_then(|v| v.as_array()).and_then(|a| a.last()).cloned();
    if doc.get("workbench").is_some() {
        let parts = last("instants")
            .filter(|_| !at_init)
            .and_then(|i| i.get("parts").cloned())
            .or_else(|| doc.get("init").cloned())
            .expect("parts");
        for p in parts.as_array().expect("a list") {
            let name = p.get("part").and_then(|n| n.as_str()).unwrap_or("").to_owned();
            for l in lines(p).lines() {
                rows.push((name.clone(), l.to_owned()));
            }
        }
    } else {
        let snap = last("steps").or_else(|| doc.get("init").cloned()).expect("a snapshot");
        for l in lines(&snap).lines() {
            rows.push((String::new(), l.to_owned()));
        }
    }
    rows
}

#[test]
fn lens_bench_waits_a_second_and_prints_the_text_hooks_wb_play_prints_then() {
    let open = example("lens-bench", "lens-bench.bench");
    let mut host = Disk::of("lens-bench", &open);
    let mut page = Page::open(open);
    let b = page.run_script("wait for=1\nprint pane=design\nprint pane=stage\nrecord file=r.json\n");
    assert!(!b.failed(), "{}", batch_text(&b));
    let t = at_rows(&b)[0];
    let until = wb_run::Seconds::from_f64(t).unwrap().text();
    // the page plays its Controls' first picks into the run as it opens, which its log holds: `wb play` plays that log
    let record = file_of(&b);
    let rec = wb_base::parse(&record).expect("a record");
    let log = wb_base::Value::object([
        ("format", wb_base::Value::string("wb-run-log")),
        ("program", rec.get("workbench").cloned().unwrap()),
        ("seed", rec.get("seed").cloned().unwrap()),
        ("inputs", rec.get("inputs").cloned().unwrap()),
    ]);
    host.extra = Some(("log.json".into(), wb_base::canonical(&log)));
    let want = played_text(
        &host,
        &[
            "play",
            "lens-bench.bench",
            "log.json",
            "--until",
            &until,
            "--last",
            "--json",
        ],
        // both make the instant at 0 ([wb.instant-zero]), a `.clock(.none)` workbench's only one before an input
        false,
    );
    assert!(
        !rec.get("instants")
            .and_then(|i| i.as_array())
            .is_none_or(|i| i.is_empty()),
        "the page's record holds the instant at 0: {record}"
    );
    assert!(!want.is_empty(), "wb play shows text for Lens Bench");
    assert_eq!(text_rows(&b), want, "{}", batch_text(&b));
}

/// The text of the first file a batch's blocks made.
fn file_of(b: &Batch) -> String {
    b.blocks
        .iter()
        .flat_map(|bl| bl.rows.iter())
        .find_map(|r| match r {
            Row::File { bytes, .. } => Some(String::from_utf8(bytes.clone()).unwrap()),
            _ => None,
        })
        .expect("a file row")
}

#[test]
fn the_fm_synth_waits_a_second_on_its_audio_clock_and_prints_the_text_wb_bench_play_prints_then() {
    let open = example("fm-synth", "fm-synth.bench");
    let host = Disk::of("fm-synth", &open);
    let mut page = Page::open(open);
    let b = page.run_script("wait for=1\nprint\n");
    assert!(!b.failed(), "{}", batch_text(&b));
    let t = at_rows(&b)[0];
    assert!((t - 1.0).abs() < 0.01, "the audio clock moved a second: {t}");
    let until = wb_run::Seconds::from_f64(t).unwrap().text();
    let want = played_text(
        &host,
        &[
            "bench",
            "play",
            "fm-synth.bench",
            "--program",
            page.run().live().expect("a run").program(),
            "--until",
            &until,
            "--last",
            "--json",
        ],
        false,
    );
    assert!(want.iter().any(|(_, l)| l.contains("voices sounding")), "{want:?}");
    let got: Vec<(String, String)> = text_rows(&b).into_iter().map(|(_, l)| (String::new(), l)).collect();
    assert_eq!(got, want, "{}", batch_text(&b));
}

#[test]
fn a_plain_program_runs_on_the_clock_and_pauses_and_resumes_as_the_timeline_does() {
    let mut page = Page::open(program(&counter_text()));
    let b = page.run_script("wait for=1\nprint\npause\nwait for=1\nprint\nresume\nwait for=0.5\nprint\n");
    assert!(!b.failed(), "{}", batch_text(&b));
    let texts: Vec<String> = text_rows(&b).into_iter().map(|(_, l)| l).collect();
    // a tick Program steps at T = 0 too: eleven instants by T = 1
    assert_eq!(texts, ["n = 11", "n = 11", "n = 16"], "{}", batch_text(&b));
    assert_eq!(page.clock(), 2.5, "the clock moved while paused too");
    let _ = COUNTER;
}

/// A Program that checks, with a clock and a `text` hook but no `ui` block: the page opens it and runs nothing
/// (rB0VT2).
const NO_VIEWS: &str = "bench 1\n\
record Count { n: int }\n\
pub builder Solo { step: int in 1...5 = 1 }\n\
pub language Solo {\n\
  fn clock(p: Solo) -> Clock { return .tick(seconds: 0.1) }\n\
  fn init(p: Solo) -> Count { return Count(n: 0) }\n\
  fn step(st: inout Count, p: Solo) { st.n += p.step }\n\
  fn text(st: Count, p: Solo) -> String { return \"n = {st.n}\" }\n\
}\n\
pub let solo = Solo().step(1)\n";

#[test]
fn a_wait_on_a_page_with_no_run_fails_saying_so() {
    let mut page = Page::open(program(NO_VIEWS));
    // the file checks: the page holds no run because the Program has no views, not because it does not build
    let b = page.run_script("diagnostics\n");
    assert!(!b.failed(), "{}", batch_text(&b));
    let b = page.run_script("wait for=2\nexpect state=n value=1\n");
    let first = &b.blocks[0];
    assert!(
        matches!(&first.status, Status::Error { code, .. } if code == "WB024"),
        "the wait said ok to a Program that opens no run: {}",
        batch_text(&b)
    );
    let text = batch_text(&b);
    assert!(text.contains("no run"), "{text}");
    assert!(text.contains("diagnostics"), "the failure teaches: {text}");
    // the clock did not move: a failed act changes nothing after it
    assert_eq!(page.clock(), 0.0);
}

#[test]
fn a_wait_with_a_run_still_moves_the_clock() {
    let mut page = Page::open(program(&counter_text()));
    let b = page.run_script("wait for=0.5\n");
    assert!(!b.failed(), "{}", batch_text(&b));
    assert_eq!(page.clock(), 0.5);
}

#[test]
fn seek_moves_the_run_as_the_timeline_scrubber_does_and_leaves_no_work_undrained() {
    let mut page = Page::open(program(&counter_text()));
    let b = page.run_script("wait for=2\nseek t=0.5\nprint\nseek t=1.5\nprint\n");
    assert!(!b.failed(), "{}", batch_text(&b));
    let texts: Vec<String> = text_rows(&b).into_iter().map(|(_, l)| l).collect();
    assert_eq!(texts, ["n = 6", "n = 16"], "{}", batch_text(&b));
    assert!(!page.run().has_more(), "the run worker's More was drained");
}

#[test]
fn a_program_with_an_error_shows_its_console_line_in_diagnostics_and_the_command_fails() {
    let mut page = Page::open(program("bench 1\nfn one() -> int { return \"text\" }\n"));
    let b = page.run_script("diagnostics\n");
    let block = &b.blocks[0];
    let diags: Vec<&String> = block
        .rows
        .iter()
        .filter_map(|r| match r {
            Row::Diag(l) => Some(l),
            _ => None,
        })
        .collect();
    let want: Vec<String> = page.session().diagnostics().iter().map(|e| e.console_line()).collect();
    assert!(
        !want.is_empty() && want.iter().any(|l| l.contains(" error: ")),
        "{want:?}"
    );
    assert_eq!(diags, want.iter().collect::<Vec<_>>());
    assert!(
        matches!(&block.status, Status::Error { code, .. } if code == "WB021"),
        "{block:?}"
    );
    assert!(batch_text(&b).contains("main.bench 2:"), "{}", batch_text(&b));
}

#[test]
fn a_clean_program_lists_no_error_and_diagnostics_is_ok() {
    let mut page = Page::open(program(&counter_text()));
    let b = page.run_script("diagnostics\n");
    assert_eq!(b.blocks[0].status, Status::Ok, "{}", batch_text(&b));
}

/// Two runs of one script over a page, printed as text and as JSON.
fn two_runs_print_the_same(open: fn() -> Open) {
    let script = "wait for=0.75\nprint\nnames\n@1.25 print\nseek t=0.5\nresume\nwait for=0.25\nprint\ndiagnostics\n";
    let run = || {
        let mut p = Page::open(open());
        let b = p.run_script(script);
        (batch_text(&b), batch_json(&b))
    };
    assert_eq!(run(), run());
}

#[test]
fn two_runs_of_the_same_commands_print_the_same() {
    two_runs_print_the_same(|| program(&counter_text()));
}

/// The two example workbenches are seconds of a debug build's work each (the FM synth renders audio on its wait), so
/// the fast suite runs the counter above.
#[test]
#[ignore = "prerelease"]
fn two_runs_of_the_same_commands_print_the_same_on_the_example_workbenches() {
    two_runs_print_the_same(|| example("fm-synth", "fm-synth.bench"));
    two_runs_print_the_same(|| example("lens-bench", "lens-bench.bench"));
}

#[test]
fn a_failed_act_cascades_the_acts_and_assertions_after_it_but_a_failed_assertion_does_not() {
    // on the counter, whose run a `wait` moves: a file that does not build opens no run, and a `wait` there
    // fails (rB0VT2), so the cascade is driven by a failed `edit` after a failed `expect`
    let mut page = Page::open(program(&counter_text()));
    let b = page.run_script(
        "expect state=n value=999\n\
         edit file=main.bench find=zzz with=q\n\
         wait for=1\n\
         diagnostics\n\
         print\n\
         not-a-verb\n",
    );
    let st: Vec<&Status> = b.blocks.iter().map(|x| &x.status).collect();
    assert!(st[0].failed(), "the assertion that did not hold fails");
    assert!(st[1].failed(), "a find text that occurs no time fails");
    assert_eq!(st[2], &Status::Cascaded { line: 2 });
    assert_eq!(st[3], &Status::Cascaded { line: 2 });
    assert_eq!(st[4], &Status::Ok, "a look still runs");
    assert!(st[5].failed(), "a line that does not parse fails");
    assert_eq!(b.counts(), (1, 3, 2));
    let text = batch_text(&b);
    assert!(text.ends_with("1 ok, 3 failed, 2 cascaded\n"), "{text}");
    assert!(text.contains("cascaded: not run (line 2 failed)"), "{text}");
}

#[test]
fn ask_is_a_note_not_run_headless() {
    let mut page = Page::open(program(&counter_text()));
    let b = page.run_script("ask q=why");
    assert!(matches!(&b.blocks[0].status, Status::Note(n) if n.contains("not run headless")));
}

#[test]
fn at_t_runs_the_clock_to_t_and_a_time_passed_is_refused() {
    let mut page = Page::open(program(&counter_text()));
    let b = page.run_script("@0.5 print\n@0.25 print\n");
    assert_eq!(b.blocks[0].status, Status::Ok);
    assert_eq!(text_rows(&b)[0].1, "n = 6");
    assert!(matches!(&b.blocks[1].status, Status::Error { code, .. } if code == "WB023"));
    assert_eq!(page.clock(), 0.5);
}

#[test]
fn names_lists_panes_params_programs_and_every_element_that_takes_a_gesture() {
    let mut page = Page::open(program(&counter_text()));
    let b = page.run_script("names\n");
    let text = batch_text(&b);
    assert!(text.contains("pane show pane=board"), "{text}");
    assert!(text.contains("param set param=speed value="), "{text}");
    assert!(text.contains("program open name=counter"), "{text}");
    // the view's elements that take a gesture: a keyed one by its key, an unkeyed one by its place among its siblings,
    // each with its landed point and label
    assert!(text.contains("element press el=board/bump"), "{text}");
    assert!(text.contains("label \"Bump\""), "{text}");
    assert!(text.contains("element hold el=board/1"), "{text}");
}

#[test]
fn record_hands_the_runs_record_to_the_executable_to_write() {
    let mut page = Page::open(program(&counter_text()));
    let b = page.run_script("wait for=0.5\nrecord file=run.json\n");
    let file = b.blocks[1]
        .rows
        .iter()
        .find_map(|r| match r {
            Row::File { path, bytes } => Some((path.clone(), String::from_utf8(bytes.clone()).unwrap())),
            _ => None,
        })
        .expect("a file row");
    assert_eq!(file.0, "run.json");
    assert!(file.1.contains("\"wb-run-record\""), "{}", file.1);
    let mut lens = Page::open(example("lens-bench", "lens-bench.bench"));
    let b = lens.run_script("record file=wb.json\n");
    assert!(
        matches!(&b.blocks[0].rows[..], [Row::File { bytes, .. }] if String::from_utf8_lossy(bytes).contains("\"wb-workbench-record\"")),
        "{}",
        batch_text(&b)
    );
}

#[test]
fn the_json_form_is_one_object_per_command_from_the_same_rows() {
    let mut page = Page::open(program(&counter_text()));
    let b = page.run_script("wait for=1\nprint\nnope\n");
    let json = batch_json(&b);
    let lines: Vec<&str> = json.lines().collect();
    assert_eq!(lines.len(), 4, "three commands and the summary: {json}");
    let first = wb_base::parse(lines[1]).expect("an object");
    assert_eq!(first.get("command").and_then(|c| c.as_str()), Some("print"));
    assert_eq!(first.get("status").and_then(|c| c.as_str()), Some("ok"));
    let rows = first.get("rows").and_then(|r| r.as_array()).expect("rows");
    assert!(
        rows.iter()
            .any(|r| r.get("kind").and_then(|k| k.as_str()) == Some("text"))
    );
    let last = wb_base::parse(lines[3]).unwrap();
    assert_eq!(last.get("failed").and_then(|n| n.as_f64()), Some(1.0));
}

#[test]
fn lens_bench_opens_its_panels_with_widths_answered_and_prints_each_pane() {
    let mut page = Page::open(example("lens-bench", "lens-bench.bench"));
    assert!(
        page.run().bench().is_some(),
        "the run was asked for, taken and its report applied"
    );
    let b = page.run_script("print\n");
    let text = batch_text(&b);
    assert!(text.contains("  view "), "a pane's outline: {text}");
    assert!(!text.contains("unmeasured"), "the panels' widths were answered: {text}");
}

#[test]
fn a_command_that_moved_the_run_says_how_many_nodes_of_each_view_it_changed() {
    let mut page = Page::open(program(&counter_text()));
    let b = page.run_script("wait for=1\nprint pane=counter\n");
    assert!(
        b.blocks[0]
            .rows
            .iter()
            .any(|r| matches!(r, Row::Changed { pane, count } if pane == "board" && *count > 0)),
        "{}",
        batch_text(&b)
    );
    assert!(batch_text(&b).contains("  view board  "), "{}", batch_text(&b));
    assert!(
        !b.blocks[1].rows.iter().any(|r| matches!(r, Row::Changed { .. })),
        "a look changes nothing"
    );
}

#[test]
fn the_headless_codes_share_the_pages_registry_and_each_has_a_catalog_line() {
    let mut registry = wb_base::Registry::new();
    registry.add_all(wb_core::live::CODES).unwrap();
    registry.add_all(wb_core::session_run::CODES).unwrap();
    registry
        .add_all(wb_core::headless::CODES)
        .expect("unique among the page's WB codes");
    for c in wb_core::headless::CODES {
        let out = run_cli(
            &["help".to_owned(), c.code.to_owned()],
            &Disk::of("lens-bench", &program("")),
        );
        assert!(out.stdout.contains(c.code), "{}: {}{}", c.code, out.stdout, out.stderr);
    }
}
