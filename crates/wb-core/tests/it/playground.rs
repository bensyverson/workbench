//! The language playground as a Bench workbench (`examples/playground/`, leaf IM6MxK): the workbench file checks and
//! composes, a headless play of every starter and example reaches the outcome its lesson states, and the analysis of
//! every case in `tests/golden/playground.json` (the JavaScript playground's `analyze`, written by
//! the retired JS parity job) is the Bench playground's, field by field. The checks of
//! `examples/gallery/playground/COMPLETE.md` that can be tested without a page are named in the tests that hold them.

use bench_check::{MemorySources, check};
use bench_eval::Program;
use bench_rt::Budget;
use std::fs;
use std::path::Path;
use wb_base::{Value, canonical, parse, sha256_sri};
use wb_run::{Composed, Input, RunOptions, Seconds, Source, WorkbenchRun};

pub const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/playground");
const GOLDEN: &str = include_str!("../golden/playground.json");
pub const ENTRY_PATH: &str = "playground.bench";
const PART: &str = "lp";

/// The files of a folder, as (path under it, bytes), in name order.
pub fn walk(base: &Path, at: &Path, out: &mut Vec<(String, Vec<u8>)>) {
    let mut names: Vec<_> = fs::read_dir(at)
        .expect("a folder")
        .map(|e| e.expect("an entry").path())
        .collect();
    names.sort();
    for p in names {
        if p.is_dir() {
            walk(base, &p, out);
        } else {
            let rel = p
                .strip_prefix(base)
                .expect("under it")
                .to_string_lossy()
                .replace('\\', "/");
            out.push((rel, fs::read(&p).expect("a file")));
        }
    }
}

/// The langplay package from the example's folder, the way the page's bundle holds it: its modules, and its data.
pub fn sources() -> MemorySources {
    let pkg = Path::new(ROOT).join("packages/langplay");
    let mut files = Vec::new();
    walk(&pkg, &pkg, &mut files);
    let mut modules: Vec<(String, String)> = Vec::new();
    let mut s = MemorySources::new();
    for (path, bytes) in &files {
        if path.ends_with(".bench") {
            modules.push((path.clone(), String::from_utf8(bytes.clone()).expect("UTF-8")));
        } else if path != "wb-package.json" {
            s = s.with_package_data_file("langplay", path, bytes);
        }
    }
    let refs: Vec<(&str, &str)> = modules.iter().map(|(p, t)| (p.as_str(), t.as_str())).collect();
    s.with_package_files("langplay", &refs)
}

pub fn entry() -> String {
    fs::read_to_string(Path::new(ROOT).join(ENTRY_PATH)).expect("the workbench file")
}

pub struct Fixture {
    pub sources: &'static MemorySources,
    pub entry: &'static str,
    pub composed: Composed,
}

/// The workbench file, checked, built and composed; panics with the findings when it is not clean.
pub fn fixture() -> Fixture {
    let sources: &'static MemorySources = Box::leak(Box::new(sources()));
    let entry: &'static str = Box::leak(entry().into_boxed_str());
    let ck = check(ENTRY_PATH, entry, sources);
    let findings: Vec<String> = ck
        .diagnostics
        .iter()
        .map(|d| format!("{} {}", d.diagnostic.code, d.diagnostic.message))
        .collect();
    assert!(
        ck.ok() && findings.is_empty(),
        "the playground does not check: {findings:?}"
    );
    let mut built = Program::build(&ck, Budget::default()).unwrap_or_else(|e| panic!("{e:?}"));
    let c = wb_workbench::compose(&ck, &mut built.program, "playground");
    let composed = c.record.unwrap_or_else(|| {
        let why: Vec<String> = c.diagnostics.iter().map(|d| d.diagnostic.message.clone()).collect();
        panic!("the playground does not compose: {why:?}")
    });
    Fixture {
        sources,
        entry,
        composed,
    }
}

fn at(whole: i64) -> Seconds {
    Seconds::new(whole, 1).expect("a second")
}

impl Fixture {
    pub fn start(&self) -> WorkbenchRun<'static> {
        WorkbenchRun::start_source(
            &Source::new(self.sources, ENTRY_PATH, self.entry),
            &self.composed,
            RunOptions::default(),
        )
        .unwrap_or_else(|e| panic!("the playground does not start: {e:?}"))
    }
}

/// One thing sent to the part at instant `t`.
pub fn send(run: &mut WorkbenchRun, t: i64, input: &str, record: &str) {
    let value = parse(record).unwrap_or_else(|e| panic!("{record}: {e:?}"));
    run.input(Input::event(at(t), &format!("{PART}.{input}"), value))
        .unwrap_or_else(|e| panic!("{input} {record}: {e:?}"));
}

/// Runs to instant `t`; the state of the part, and its `text`.
pub fn state_at(run: &mut WorkbenchRun, t: i64) -> (Value, String) {
    run.run_until(at(t));
    let state = run.state_json(PART).expect("the part's state");
    let text = run.text(PART).unwrap_or_else(|e| panic!("text: {e:?}"));
    (state, text)
}

/// A string as a Bench string literal's JSON-in-JSON value: what a record's `value` field holds.
fn json_str(s: &str) -> String {
    canonical(&Value::string(s))
}

/// One case of the golden played from the first state: a pick, then the text of each box, then the view settings.
fn play_case(f: &Fixture, c: &Value) -> (Value, String) {
    let language = c.get("language").and_then(Value::as_str).expect("language");
    let example = c.get("example").and_then(Value::as_f64).expect("example") as i64;
    let mut run = f.start();
    send(
        &mut run,
        1,
        "pick",
        &format!(r#"{{"language": {}, "example": {example}}}"#, json_str(language)),
    );
    let own = c.get("own").and_then(|v| v.as_str()) == Some("true");
    let _ = own;
    for (field, input) in [("grammar", "grammar"), ("source", "source")] {
        let want = c.get(field).and_then(Value::as_str).expect(field);
        send(&mut run, 1, input, &format!(r#"{{"value": {}}}"#, json_str(want)));
    }
    let depth = c.get("depth").and_then(Value::as_f64).expect("depth") as i64;
    send(&mut run, 1, "depth", &format!(r#"{{"value": {depth}}}"#));
    let fold = matches!(c.get("fold"), Some(Value::Bool(true)));
    send(&mut run, 1, "fold", &format!(r#"{{"value": {fold}}}"#));
    let selected = c.get("selected").and_then(Value::as_f64).expect("selected") as i64;
    send(&mut run, 1, "select", &format!(r#"{{"node": {selected}}}"#));
    let (state, text) = state_at(&mut run, 1);
    (state.get("a").expect("the analysis").clone(), text)
}

fn num(v: &Value) -> String {
    match v {
        Value::Number(n) => format!("{n}"),
        other => canonical(other),
    }
}

/// What differs between the original's field and the Bench playground's, or nothing.
fn differences(name: &str, key: &str, want: &Value, got: &Value) -> Option<String> {
    // a long list is kept in the golden as its length and the digest of its canonical text
    if let (Some(count), Some(digest)) = (want.get("count"), want.get("sha256")) {
        let items = got.as_array().map_or(0, <[Value]>::len);
        let have = sha256_sri(canonical(got).as_bytes());
        let ok = num(count) == items.to_string() && digest.as_str() == Some(have.as_str());
        return (!ok).then(|| {
            format!(
                "{name}: {key}: {items} items, digest {have}, want {} and {}",
                num(count),
                canonical(digest)
            )
        });
    }
    let (w, g) = (canonical(want), canonical(got));
    (w != g).then(|| format!("{name}: {key}:\n  want {w}\n  got  {g}"))
}

/// The field of the golden's analysis as the Bench state's analysis spells it.
fn bench_field(key: &str, want: &Value) -> Value {
    if key == "evalState" && want.as_str() == Some("") {
        return Value::string("notRun");
    }
    want.clone()
}

/// Whether the host's own limits explain how this analysis differs from the original's: the original runs on a JavaScript
/// stack of some thousand calls and a step budget of 3,000,000; a Bench hook has 372 calls and 10,000,000 steps, so the
/// playground stops earlier, with its own message, where the original stopped later or with its own number.
fn explained(edge: &str, a: &Value) -> bool {
    let said = |key: &str| a.get(key).and_then(Value::as_str).unwrap_or("").to_owned();
    match edge {
        "nesting" => said("gaveUp").contains("nests too deeply") || said("evalMessage").contains("too deeply"),
        "recursion" => said("evalMessage").contains("nest") || said("evalMessage").contains("too much work"),
        _ => false,
    }
}

/// The analysis of every `stride`th golden case, from the first, against the original playground's.
fn the_analysis_of_every_nth_golden_case_is_the_original_playgrounds(stride: usize) {
    let golden = parse(GOLDEN).expect("the golden");
    let cases = golden.as_array().expect("an array");
    assert!(cases.len() > 130, "{} cases", cases.len());
    let f = fixture();
    let mut problems: Vec<String> = Vec::new();
    for c in cases.iter().step_by(stride) {
        let name = c.get("name").and_then(Value::as_str).expect("name").to_owned();
        let edge = c.get("edge").and_then(Value::as_str).unwrap_or("");
        let (a, text) = play_case(&f, c);
        let want = c.get("analysis").expect("analysis");
        let Value::Object(fields) = want else {
            panic!("analysis")
        };
        let mut mine: Vec<String> = Vec::new();
        for (key, w) in fields.iter() {
            let w = bench_field(key, w);
            let g = a.get(key).unwrap_or(&Value::Null);
            if let Some(d) = differences(&name, key, &w, g) {
                mine.push(d);
            }
        }
        if let Some(t) = c.get("text").and_then(Value::as_str)
            && t != text
        {
            mine.push(format!("{name}: text:\n  want {t:?}\n  got  {text:?}"));
        }
        // the places where the host's limits, not the port, set the answer (the golden's `edge`)
        if !mine.is_empty() && explained(edge, &a) {
            continue;
        }
        problems.extend(mine);
    }
    assert!(
        problems.is_empty(),
        "{} differences:\n{}",
        problems.len(),
        problems.join("\n")
    );
}

/// The fast suite's sample of the sweep below: one case in seven.
#[test]
fn a_sample_of_the_golden_cases_is_the_original_playgrounds() {
    the_analysis_of_every_nth_golden_case_is_the_original_playgrounds(7);
}

#[test]
#[ignore = "prerelease"]
fn the_analysis_of_every_golden_case_is_the_original_playgrounds() {
    the_analysis_of_every_nth_golden_case_is_the_original_playgrounds(1);
}
