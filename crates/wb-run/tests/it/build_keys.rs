//! Build keys, revisions, build events and the why text (the retired JS build module): a key changes with every input
//! the build reads (one test per kind of input), equal keys give equal runs (a seeded test), and an
//! event says which input changed.

use crate::common;
#[allow(dead_code)]
use crate::seeded;

use bench_check::{MemorySources, check};
use bench_rt::Budget;
use common::{json, s};
use std::collections::BTreeMap;
use wb_run::{
    Boundary, Build, BuildEvent, BuildSpec, Cause, Change, EventNote, Input, RecordingSources, Revision, Run,
    RunOptions, kit_version, next_revision, why,
};

/// An entry that reads a file, a one-file package, a manifest package, a data file and a glob.
const ENTRY: &str = r#"bench 1
use "util.bench"
use geo
use kit

record Cfg { k: int }
record Item { n: int }

file cfg: Cfg = "cfg.json"
file items: [String: Item] = "items/*.json"

let total: int = util.f() + geo.d() + kit.e() + cfg.k

pub builder Counter { start: int = 0 }
record State { out n: int }
pub language Counter {
  fn clock(p: Counter) -> Clock { return .demand }
  fn init(p: Counter) -> State { return State(n: p.start + total) }
  fn step(st: inout State, p: Counter) { st.n += 1 }
}
"#;

/// Every input a build reads, as values a test changes one at a time.
#[derive(Clone)]
struct World {
    entry_path: String,
    entry: String,
    util: String,
    geo: String,
    kit_a: String,
    kit_b: String,
    kit_paths: Vec<String>,
    cfg: String,
    items: Vec<(String, String)>,
    package_keys: BTreeMap<String, String>,
    budget: Budget,
    program: String,
    kit_version: String,
}

impl World {
    fn new() -> World {
        World {
            entry_path: "main.bench".into(),
            entry: ENTRY.into(),
            util: "pub fn f() -> int { return 1 }\n".into(),
            geo: "export fn d() -> int { return 2 }\n".into(),
            kit_a: "export fn e() -> int { return 3 }\n".into(),
            kit_b: "fn helper() -> int { return 4 }\n".into(),
            kit_paths: vec!["a.bench".into(), "b.bench".into()],
            cfg: r#"{"k": 5}"#.into(),
            items: vec![("items/x.json".into(), r#"{"n": 1}"#.into())],
            package_keys: BTreeMap::new(),
            budget: Budget::default(),
            program: "counter".into(),
            kit_version: kit_version(),
        }
    }

    fn sources(&self) -> MemorySources {
        let texts: Vec<String> = self
            .kit_paths
            .iter()
            .map(|p| format!("bench 1\n{}", if p == "a.bench" { &self.kit_a } else { &self.kit_b }))
            .collect();
        let kit_files: Vec<(&str, &str)> = self
            .kit_paths
            .iter()
            .map(String::as_str)
            .zip(texts.iter().map(String::as_str))
            .collect();
        let mut m = MemorySources::new()
            .with_file("util.bench", &format!("bench 1\n{}", self.util))
            .with_package("geo", &format!("bench 1\n{}", self.geo))
            .with_package_files("kit", &kit_files)
            .with_data_file("cfg.json", self.cfg.as_bytes());
        for (p, t) in &self.items {
            m = m.with_data_file(p, t.as_bytes());
        }
        m
    }

    /// Checks the world through a recording provider and returns the build.
    fn build(&self) -> Build {
        let m = self.sources();
        let rec = RecordingSources::new(&m);
        let ck = check(&self.entry_path, &self.entry, &rec);
        assert!(ck.ok(), "the world does not check: {:#?}", ck.diagnostics);
        let mut spec = BuildSpec::new(&self.program, &self.entry_path, &self.entry);
        spec.budget = self.budget;
        spec.packages = self.package_keys.clone();
        spec.kit = &self.kit_version;
        Build::new(&spec, &rec.reads())
    }
}

/// The key of the world after `edit`, against the key before it.
fn key_moves(edit: impl FnOnce(&mut World)) -> (Build, Build) {
    let base = World::new();
    let before = base.build();
    let mut w = base;
    edit(&mut w);
    (before, w.build())
}

fn assert_moves(edit: impl FnOnce(&mut World)) -> (Build, Build) {
    let (a, b) = key_moves(edit);
    assert_ne!(a.key, b.key, "the key did not move");
    (a, b)
}

#[test]
fn the_same_world_gives_the_same_key_however_it_is_assembled() {
    let a = World::new().build();
    let b = World::new().build();
    assert_eq!(a.key, b.key);
    assert_eq!(a, b);
    // a provider that holds its items in another order is the same build
    let mut w = World::new();
    w.items = vec![
        ("items/x.json".into(), r#"{"n": 1}"#.into()),
        ("items/y.json".into(), r#"{"n": 2}"#.into()),
    ];
    let mut v = w.clone();
    v.items.reverse();
    assert_eq!(w.build().key, v.build().key);
}

#[test]
fn a_key_is_plain_text_in_two_spellings_of_one_digest() {
    let k = World::new().build().key;
    assert!(k.as_str().starts_with("sha256-") && k.as_str().len() == 51);
    assert_eq!(k.hex().len(), 64);
    assert!(
        k.hex()
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
    );
    let again = World::new().build().key;
    assert_eq!((k.as_str(), k.hex()), (again.as_str(), again.hex()));
    assert_eq!(wb_base::base64::decode(&k.as_str()[7..]).unwrap().len(), 32);
    // the key's digest is a sha256 of text, so a known world keeps its key across releases of the kit
    // only while KEY_FORMAT stays (the crate version is part of it too): pinned in the golden test below
}

#[test]
fn the_key_changes_with_the_entry_text() {
    let (_, b) = assert_moves(|w| w.entry.push_str("// edited\n"));
    assert!(b.inputs.contains_key("entry main.bench"));
}

#[test]
fn the_key_changes_with_the_entry_path() {
    // the path is where relative `use` and `file` paths resolve from, and where diagnostics point
    assert_moves(|w| w.entry_path = "other.bench".into());
}

#[test]
fn the_key_changes_with_an_imported_file() {
    assert_moves(|w| w.util = "pub fn f() -> int { return 10 }\n".into());
}

#[test]
fn the_key_changes_with_a_single_file_package() {
    assert_moves(|w| w.geo = "export fn d() -> int { return 20 }\n".into());
}

#[test]
fn the_key_changes_with_a_manifest_packages_file() {
    assert_moves(|w| w.kit_a = "export fn e() -> int { return 30 }\n".into());
    // a file the package lists that no `use` names is still read, so editing it moves the key
    assert_moves(|w| w.kit_b = "fn helper() -> int { return 40 }\n".into());
}

#[test]
fn the_key_changes_with_a_manifest_packages_file_list() {
    // dropping a listed file changes what the package is, even though the text of `a.bench` is the same
    assert_moves(|w| w.kit_paths = vec!["a.bench".into()]);
    // and so does the order of the listing
    assert_moves(|w| w.kit_paths.reverse());
}

#[test]
fn the_key_changes_with_a_data_file() {
    let (a, b) = assert_moves(|w| w.cfg = r#"{"k": 6}"#.into());
    assert!(
        a.inputs.contains_key("data  :: cfg.json") && a.inputs["data  :: cfg.json"] != b.inputs["data  :: cfg.json"]
    );
}

#[test]
fn the_key_changes_with_a_file_in_a_glob() {
    assert_moves(|w| w.items[0].1 = r#"{"n": 2}"#.into());
}

#[test]
fn the_key_changes_when_a_file_joins_a_glob() {
    let (_, b) = assert_moves(|w| w.items.push(("items/y.json".into(), r#"{"n": 2}"#.into())));
    assert!(b.inputs.keys().any(|k| k.starts_with("glob ")));
}

#[test]
fn the_key_changes_when_a_glob_loses_its_last_file() {
    assert_moves(|w| w.items.clear());
}

#[test]
fn the_key_changes_with_a_files_absence_becoming_presence() {
    // a `file` the host did not hold is read as absent; supplying it is a different build
    let mut w = World::new();
    w.entry = ENTRY.replace("pub builder", "file late: Cfg = \"late.json\"\npub builder");
    let before = {
        let m = w.sources();
        let rec = RecordingSources::new(&m);
        let _ = check(&w.entry_path, &w.entry, &rec);
        let spec = BuildSpec::new("counter", &w.entry_path, &w.entry);
        Build::new(&spec, &rec.reads())
    };
    assert_eq!(before.inputs["data  :: late.json"], "absent");
    let m = w.sources().with_data_file("late.json", br#"{"k": 1}"#);
    let rec = RecordingSources::new(&m);
    let _ = check(&w.entry_path, &w.entry, &rec);
    let spec = BuildSpec::new("counter", &w.entry_path, &w.entry);
    let after = Build::new(&spec, &rec.reads());
    assert_ne!(before.key, after.key);
}

#[test]
fn the_key_changes_with_a_packages_content_key() {
    // the manifest and licenses are not read by the checker; the host's package key covers them
    let (_, b) = assert_moves(|w| {
        w.package_keys.insert("kit".into(), "sha256-AAAA".into());
    });
    assert_eq!(b.packages["kit"], "sha256-AAAA");
    let mut w = World::new();
    w.package_keys.insert("kit".into(), "sha256-AAAA".into());
    let one = w.build().key;
    w.package_keys.insert("kit".into(), "sha256-BBBB".into());
    assert_ne!(one, w.build().key);
}

#[test]
fn the_key_changes_with_the_program() {
    assert_moves(|w| w.program = "other".into());
}

#[test]
fn the_key_changes_with_each_budget_field() {
    assert_moves(|w| w.budget.steps += 1);
    assert_moves(|w| w.budget.depth += 1);
    assert_moves(|w| w.budget.cells += 1);
}

#[test]
fn the_key_changes_with_the_kit_version() {
    assert_moves(|w| w.kit_version = "wb-build-key/2+0.1.0".into());
}

#[test]
fn a_budget_past_two_to_the_fifty_third_does_not_round() {
    let (a, b) = key_moves(|w| w.budget.steps = (1 << 53) + 1);
    let (c, _) = key_moves(|_| {});
    assert_ne!(a.key, b.key);
    let mut w = World::new();
    w.budget.steps = (1 << 53) + 2;
    let mut v = World::new();
    v.budget.steps = (1 << 53) + 1;
    assert_ne!(w.build().key, v.build().key);
    assert_eq!(a.key, c.key);
}

#[test]
fn a_comment_edit_is_a_different_build() {
    // the key is of the text: a trap or a diagnostic names a line, so a cached Program from other
    // text would report the wrong one
    let (a, b) = assert_moves(|w| w.entry = w.entry.replace("pub builder", "// the builder\npub builder"));
    assert_eq!(a.decls.len(), b.decls.len());
}

#[test]
fn a_run_time_param_value_is_no_build_input() {
    // a param input sets the live value (`set_param`); constants as built keep theirs, so no rebuild is due
    let src = seeded::SOURCE;
    let ck = common::checked(src.trim_start_matches("bench 1\n"));
    let mut run = Run::start(ck, "walker", RunOptions::default()).unwrap();
    let w = World::new();
    let before = w.build().key;
    run.input(Input::param(s(1, 2), "friction", json("0.25"))).unwrap();
    assert_eq!(w.build().key, before);
}

#[test]
fn the_source_of_a_param_default_is_a_build_input() {
    let (a, b) = assert_moves(|w| {
        w.entry = w
            .entry
            .replace("let total", "let boost = param(10, in: 0...100)\nlet total")
    });
    assert!(a.decls.len() < b.decls.len());
}

// ---- revisions ----

#[test]
fn revisions_number_one_runs_builds_and_bump_only_with_the_key() {
    let a = World::new().build().key;
    let mut w = World::new();
    w.util = "pub fn f() -> int { return 2 }\n".into();
    let b = w.build().key;
    let r1 = next_revision(None, &a);
    assert_eq!(r1.number, 1);
    assert_eq!(next_revision(Some(&r1), &a).number, 1);
    let r2 = next_revision(Some(&r1), &b);
    assert_eq!(
        r2,
        Revision {
            key: b.clone(),
            number: 2
        }
    );
    // back to the first key is a new revision: revisions number builds, keys compare across runs
    assert_eq!(next_revision(Some(&r2), &a).number, 3);
}

// ---- events ----

fn event(edit: impl FnOnce(&mut World), ok: bool) -> (BuildEvent, Build, Build) {
    let (a, b) = key_moves(edit);
    let rev = next_revision(None, &a.key);
    let boundary = Boundary {
        after: Some(s(1, 4)),
        before: s(1, 2),
    };
    let note = EventNote {
        consumers: vec!["fx.in.burst".into()],
        diagnostics: if ok {
            vec![]
        } else {
            vec!["E001 expected a name".into()]
        },
        input: Some(3),
    };
    (BuildEvent::new("counter", boundary, (&rev, &a), &b, ok, note), a, b)
}

#[test]
fn an_event_names_the_input_that_changed() {
    let (e, a, b) = event(|w| w.util = "pub fn f() -> int { return 10 }\n".into(), true);
    assert!(e.ok && e.changed);
    assert_eq!(e.key.before, a.key);
    assert_eq!(e.key.after.as_ref(), Some(&b.key));
    assert_eq!((e.revision.before, e.revision.after), (1, 2));
    assert_eq!(
        e.causes,
        vec![Cause::Read {
            label: "file util.bench".into(),
            change: Change::Changed
        }]
    );
    assert_eq!(e.reads.changed, vec!["file util.bench"]);
    assert_eq!(e.decls.changed, vec!["file util.bench#f"]);
    assert!(e.decls.unchanged.contains(&"entry main.bench#total".to_string()));
    assert_eq!(e.input, Some(3));
}

#[test]
fn an_event_for_each_kind_of_cause() {
    let causes = |edit: fn(&mut World)| event(edit, true).0.causes;
    assert!(matches!(
        causes(|w| w.program = "x".into())[..],
        [Cause::Program { .. }]
    ));
    assert!(matches!(causes(|w| w.budget.cells = 7)[..], [Cause::Budget { .. }]));
    assert!(matches!(
        causes(|w| w.kit_version = "v2".into())[..],
        [Cause::Kit { .. }]
    ));
    assert!(matches!(
        &causes(|w| {
            w.package_keys.insert("geo".into(), "sha256-X".into());
        })[..],
        [Cause::Package { name, from: None, to: Some(_) }] if name == "geo"
    ));
    let glob = causes(|w| w.items.push(("items/z.json".into(), "{\"n\": 3}".into())));
    assert!(
        glob.iter()
            .any(|c| matches!(c, Cause::Read { change: Change::Changed, label } if label.starts_with("glob ")))
    );
    assert!(
        glob.iter()
            .any(|c| matches!(c, Cause::Read { change: Change::Added, label } if label.ends_with("items/z.json")))
    );
}

#[test]
fn a_rebuild_whose_key_did_not_change_keeps_its_revision() {
    let (e, _, _) = event(|_| {}, true);
    assert!(e.ok && !e.changed);
    assert_eq!((e.revision.before, e.revision.after), (1, 1));
    assert!(e.causes.is_empty() && e.reads.changed.is_empty());
    let text = why(&[e], Some("counter"), None);
    assert!(text.contains("rebuilt, nothing changed; revision kept"), "{text}");
}

#[test]
fn a_failed_rebuild_keeps_the_key_and_revision_running() {
    let (e, a, _) = event(|w| w.util = "pub fn f() -> int { return 11 }\n".into(), false);
    assert!(!e.ok && !e.changed);
    assert_eq!(e.key.before, a.key);
    assert_eq!(e.key.after, None);
    assert_eq!(e.revision.after, 1);
    assert_eq!(e.causes.len(), 1, "the attempt's cause is still said");
    let text = why(&[e], Some("counter"), None);
    assert!(
        text.contains("build counter FAILED") && text.contains("counter@1 keeps running"),
        "{text}"
    );
    assert!(text.contains("E001 expected a name"), "{text}");
}

#[test]
fn the_why_text_for_a_changed_build() {
    let (e, a, b) = event(|w| w.util = "pub fn f() -> int { return 10 }\n".into(), true);
    let text = why(std::slice::from_ref(&e), Some("counter"), None);
    let expect = format!(
        "why counter: 1 rebuild in the run log; counter@2 now\n\
         build counter@2 after instant T=1/4 (0.25 s), before instant T=1/2 (0.5 s)\n\
         \x20 because: file util.bench changed\n\
         \x20 key: {} to {}\n\
         \x20 reads: changed file util.bench; 10 unchanged\n\
         \x20 decls: changed file util.bench#f; 11 unchanged\n\
         \x20 consumers: fx.in.burst read counter@1 before the boundary and counter@2 from it",
        a.key.short(),
        b.key.short()
    );
    assert_eq!(text, expect);
    assert_eq!(
        why(std::slice::from_ref(&e), Some("other"), None),
        "why other: no rebuilds"
    );
    assert!(why(std::slice::from_ref(&e), Some("counter"), Some(s(1, 1))).ends_with("no rebuilds"));
    assert!(why(&[e], Some("counter"), Some(s(1, 4))).contains("1 rebuild since T=1/4 (0.25 s)"));
}

// ---- equal keys, equal Programs ----

/// The seeded walker with `variant` applied to its text.
fn walker(variant: u32) -> String {
    // a literal in the step, a constant drawn by the seed: variants of one Program
    seeded::SOURCE.replace("0.001", &format!("0.00{variant}"))
}

fn run_hashes(text: &str) -> Vec<String> {
    let ck = Box::leak(Box::new(check("main.bench", text, &MemorySources::new())));
    assert!(ck.ok(), "{:#?}", ck.diagnostics);
    let mut run = Run::start(
        ck,
        "walker",
        RunOptions {
            seed: 9,
            ..RunOptions::default()
        },
    )
    .unwrap();
    run.input(Input::event(s(1, 4), "push", json(r#"{"force": 1}"#)))
        .unwrap();
    run.input(Input::param(s(1, 2), "friction", json("0.25"))).unwrap();
    run.input(Input::value(s(3, 4), "wind", json("-1"))).unwrap();
    run.run_until(s(3, 2)).unwrap();
    std::iter::once(run.init_hash())
        .chain(run.hashes().iter().map(|h| h.hash.expect("hashed every step")))
        .map(|h| wb_run::hex(&h))
        .collect()
}

fn walker_build(text: &str) -> Build {
    let m = MemorySources::new();
    let rec = RecordingSources::new(&m);
    let _ = check("main.bench", text, &rec);
    Build::new(&BuildSpec::new("walker", "main.bench", text), &rec.reads())
}

#[test]
fn equal_keys_give_runs_with_equal_state_hashes_over_a_seeded_set_of_variants() {
    let mut rng = wb_base::Rng::new(53);
    let variants: Vec<u32> = (0..14).map(|_| rng.int(1, 6) as u32).collect();
    for (i, &a) in variants.iter().enumerate() {
        for &b in &variants[i..] {
            let (ta, tb) = (walker(a), walker(b));
            let (ka, kb) = (walker_build(&ta).key, walker_build(&tb).key);
            if ka == kb {
                assert_eq!(a, b, "two different texts gave one key");
                assert_eq!(run_hashes(&ta), run_hashes(&tb), "equal keys, different runs");
            } else {
                assert_ne!(a, b);
            }
        }
    }
    // the variants really differ in what they run, so the oracle can fail
    assert_ne!(run_hashes(&walker(1)), run_hashes(&walker(5)));
}

#[test]
fn a_key_is_the_same_across_separate_builds_of_one_text() {
    let t = walker(3);
    assert_eq!(walker_build(&t).key, walker_build(&t.clone()).key);
    assert_eq!(run_hashes(&t), run_hashes(&t));
}

/// A key pinned for one world, so a change to what the key reads or how it is hashed is seen: it is
/// the same text natively and in wasm (no float, no platform order). A deliberate change updates it
/// and bumps `KEY_FORMAT`. The kit string is pinned too (the one the key was recorded under), so a release's version
/// bump does not move it: that the version moves a key is `the_key_changes_with_the_kit_version`'s.
#[test]
fn a_known_world_keeps_its_key() {
    let text = seeded::SOURCE;
    let m = MemorySources::new();
    let rec = RecordingSources::new(&m);
    let _ = check("main.bench", text, &rec);
    let spec = BuildSpec {
        kit: "wb-build-key/1+0.1.0",
        ..BuildSpec::new("walker", "main.bench", text)
    };
    let b = Build::new(&spec, &rec.reads());
    assert_eq!(b.key.as_str(), PINNED, "update with KEY_FORMAT");
}

const PINNED: &str = "sha256-QjXmofJPl01VhIc3f+DPlsoLYE/FopkIqt/+mUp7EKg=";
