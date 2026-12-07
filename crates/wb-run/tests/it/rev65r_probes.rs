//! rev65r's probes of commit 8c8632f1 (package reload): what the scoped build keys could miss.

use crate::composed::*;
use bench_check::MemorySources;
use wb_run::{EngineKind, Later, RunOptions, Source, Taken, WorkbenchRun, replay_workbench_source};

const CONSTS: &str = "bench 1\nexport let K: f64 = 3.0\n";

const ENTRY: &str = "bench 1
use \"workbench\" { Workbench }
use \"relay\" { Relay }
use \"consts\" { K }
let gain = param(1.0, in: 0.0...100.0)
let a = Relay().gain(gain).rate(K)
pub let w = Workbench()
  .part(a)
  .show(a)
";

fn sources(k: &str) -> MemorySources {
    MemorySources::new()
        .with_package("relay", RELAY)
        .with_package("consts", &CONSTS.replace("3.0", k))
}

/// The entry takes a constant from a package no part is of: an edit of that package changes the part's
/// Program, so the part must be built again.
#[test]
fn an_edit_of_a_package_the_entry_reads_a_constant_from_rebuilds_the_part_that_uses_it() {
    let base: &'static MemorySources = Box::leak(Box::new(sources("3.0")));
    let v2: &'static MemorySources = Box::leak(Box::new(sources("0.5")));
    let f = fixture(base, ENTRY, "w");
    let mut run = WorkbenchRun::start_source(
        &Source::new(base, "main.bench", ENTRY),
        &f.composed,
        RunOptions::default(),
    )
    .unwrap_or_else(|e| panic!("{e:?}"));
    run.add_version("v2", v2);
    run.run_until(s(3, 1));
    let composed = fixture(v2, ENTRY, "w").composed;
    let taken = run.rebuild_now_in("v2", ENTRY, &composed);
    assert!(matches!(taken, Ok(Taken::InPlace) | Ok(Taken::NewRun(_))), "{taken:?}");
    if taken == Ok(Taken::InPlace) {
        assert_eq!(run.part("a").expect("a part").revision(), 2, "the part is stale");
    }
}

const CHAIN_ENTRY: &str = "bench 1
use \"workbench\" { Workbench }
use \"relay\" { Relay }
use \"relay2\" { Relay2 }
use \"consts\" { K }
let gain = param(1.0, in: 0.0...100.0)
let a = Relay().gain(gain).rate(1.0)
let b = Relay2().gain(gain).rate(K)
pub let w = Workbench()
  .part(a)
  .part(b)
  .show(a)
";

fn chain_sources(k: &str) -> MemorySources {
    pair_sources("").with_package("consts", &CONSTS.replace("3.0", k))
}

/// Starts `entry` on the consts at 3.0, edits them to 0.5 and rebuilds.
fn edit_consts(entry: &str) -> (WorkbenchRun<'static>, Taken) {
    let base: &'static MemorySources = Box::leak(Box::new(chain_sources("3.0")));
    let v2: &'static MemorySources = Box::leak(Box::new(chain_sources("0.5")));
    let f = fixture(base, entry, "w");
    let mut run = WorkbenchRun::start_source(
        &Source::new(base, "main.bench", Box::leak(entry.to_string().into_boxed_str())),
        &f.composed,
        RunOptions::default(),
    )
    .unwrap_or_else(|e| panic!("{e:?}"));
    run.add_version("v2", v2);
    run.run_until(s(3, 1));
    let composed = fixture(v2, entry, "w").composed;
    let taken = run.rebuild_now_in("v2", entry, &composed).expect("takes it");
    (run, taken)
}

fn revisions(run: &WorkbenchRun, names: &[&str]) -> Vec<u32> {
    names.iter().map(|n| run.part(n).expect("part").revision()).collect()
}

/// A constant the entry hands to part b from a package that is no part's: b reloads, a does not.
#[test]
fn a_constant_read_in_part_bs_chain_reloads_b_alone() {
    let (run, taken) = edit_consts(CHAIN_ENTRY);
    assert_eq!(taken, Taken::InPlace);
    assert_eq!(revisions(&run, &["a", "b"]), vec![1, 2]);
}

/// The imported name is in the entry but no part's chain reaches it: no part reloads.
#[test]
fn an_edit_of_a_package_no_chain_references_reloads_no_part() {
    let entry = CHAIN_ENTRY
        .replace("rate(K)", "rate(1.0)")
        .replace("pub let w", "let spare: f64 = K\npub let w");
    let (run, taken) = edit_consts(&entry);
    assert_eq!(taken, Taken::InPlace);
    assert_eq!(revisions(&run, &["a", "b"]), vec![1, 1]);
}

/// The constant is reached through an entry-local let and a function the let calls.
#[test]
fn a_constant_reached_through_a_let_and_a_function_is_followed() {
    let entry = CHAIN_ENTRY.replace("rate(K)", "rate(rated)").replace(
        "let a =",
        "fn scaled(x: f64) -> f64 { return x * K }\nlet rated: f64 = scaled(2.0)\nlet a =",
    );
    let (run, taken) = edit_consts(&entry);
    assert_eq!(taken, Taken::InPlace);
    assert_eq!(revisions(&run, &["a", "b"]), vec![1, 2]);
}

/// Part a takes a constant from part b's package: a edit of that package reloads a as well as b.
#[test]
fn a_constant_read_from_another_parts_package_reloads_the_part_that_reads_it() {
    let sources = |k: &str| {
        let relay2 = RELAY.replace("Relay", "Relay2");
        MemorySources::new()
            .with_package("relay", RELAY)
            .with_package("relay2", &format!("{relay2}\nexport let K3: f64 = {k}\n"))
    };
    let entry = PAIR
        .replace("use \"relay2\" { Relay2 }", "use \"relay2\" { Relay2, K3 }")
        .replace("Relay().gain(gain).rate(1.0)", "Relay().gain(gain).rate(K3)");
    let base: &'static MemorySources = Box::leak(Box::new(sources("3.0")));
    let v2: &'static MemorySources = Box::leak(Box::new(sources("0.5")));
    let entry: &'static str = Box::leak(entry.into_boxed_str());
    let f = fixture(base, entry, "w");
    let mut run = WorkbenchRun::start_source(
        &Source::new(base, "main.bench", entry),
        &f.composed,
        RunOptions::default(),
    )
    .unwrap_or_else(|e| panic!("{e:?}"));
    run.add_version("v2", v2);
    run.run_until(s(3, 1));
    let composed = fixture(v2, entry, "w").composed;
    assert_eq!(
        run.rebuild_now_in("v2", entry, &composed).expect("takes it"),
        Taken::InPlace
    );
    assert_eq!(revisions(&run, &["a", "b"]), vec![2, 2]);
}

const PICK: &str = "fn pick(s: String, x: f64) -> f64 { return x }\nlet a =";

/// A `//` inside a string is no comment: the constant after it is still in the chain.
#[test]
fn a_slash_slash_in_a_string_does_not_hide_the_constant_after_it() {
    let entry = CHAIN_ENTRY
        .replace(
            "Relay2().gain(gain).rate(K)",
            "Relay2().gain(gain).rate(pick(\"http://x\", K))",
        )
        .replace("let a =", PICK);
    let (run, taken) = edit_consts(&entry);
    assert_eq!(taken, Taken::InPlace);
    assert_eq!(revisions(&run, &["a", "b"]), vec![1, 2]);
}

/// A constant named inside a string's interpolation is read by the chain.
#[test]
fn a_constant_in_a_strings_interpolation_is_followed() {
    let entry = CHAIN_ENTRY
        .replace(
            "Relay2().gain(gain).rate(K)",
            "Relay2().gain(gain).rate(pick(\"k={K}\", 1.0))",
        )
        .replace("let a =", PICK);
    let (run, taken) = edit_consts(&entry);
    assert_eq!(taken, Taken::InPlace);
    assert_eq!(revisions(&run, &["a", "b"]), vec![1, 2]);
}

fn pair_sources(edit: &str) -> MemorySources {
    let relay2 = RELAY.replace("Relay", "Relay2");
    let relay2 = if edit.is_empty() {
        relay2
    } else {
        relay2.replace("st.heard = warm", edit)
    };
    MemorySources::new()
        .with_package("relay", RELAY)
        .with_package("relay2", &relay2)
}

const PAIR: &str = "bench 1
use \"workbench\" { Workbench }
use \"relay\" { Relay }
use \"relay2\" { Relay2 }
let gain = param(1.0, in: 0.0...100.0)
let a = Relay().gain(gain).rate(1.0)
let b = Relay2().gain(gain).rate(1.0)
pub let w = Workbench()
  .part(a)
  .part(b)
  .show(a)
";

/// A reload at a scrubbed-back T drops the later log and replays to the same hashes.
#[test]
fn a_reload_at_a_scrubbed_back_t_keeps_the_log_replayable() {
    let base: &'static MemorySources = Box::leak(Box::new(pair_sources("")));
    let v2: &'static MemorySources = Box::leak(Box::new(pair_sources("st.heard = warm + 7.0")));
    let f = fixture(base, PAIR, "w");
    let mut run = WorkbenchRun::start_source(
        &Source::new(base, "main.bench", PAIR),
        &f.composed,
        RunOptions::default(),
    )
    .unwrap_or_else(|e| panic!("{e:?}"));
    run.add_version("v2", v2);
    run.run_until(s(4, 1));
    let composed = fixture(v2, PAIR, "w").composed;
    run.rewind(s(1, 1), Later::Keep);
    assert_eq!(
        run.rebuild_now_in("v2", PAIR, &composed).expect("takes it"),
        Taken::InPlace
    );
    run.run_until(s(3, 1));
    let record = run.record();
    let r = replay_workbench_source(
        &Source::new(base, "main.bench", PAIR).with_version("v2", v2),
        &f.composed,
        &record,
        RunOptions::default(),
        &|version, text| {
            let m = if version == "v2" {
                pair_sources("st.heard = warm + 7.0")
            } else {
                pair_sources("")
            };
            Ok(fixture(&m, text, "w").composed)
        },
    )
    .unwrap_or_else(|e| panic!("{e:?}"));
    assert!(r.diverged.is_none(), "{:?}", r.diverged);
    // and the replay without the version held is refused, not silently run on the base files
    let missing = replay_workbench_source(
        &Source::new(base, "main.bench", PAIR),
        &f.composed,
        &record,
        RunOptions {
            engine: EngineKind::Tree,
            ..RunOptions::default()
        },
        &|_, text| Ok(fixture(&pair_sources(""), text, "w").composed),
    );
    assert!(
        missing.is_err(),
        "a log naming a version the host lacks must not replay"
    );
}

/// Two parts of one package both rebuild on its edit, neither disturbs the other package.
#[test]
fn two_parts_of_one_package_both_rebuild_and_the_other_package_keeps() {
    let text = PAIR
        .replace("pub let w", "let c = Relay().gain(gain).rate(1.0)\npub let w")
        .replace("  .part(b)", "  .part(b)\n  .part(c)");
    let base: &'static MemorySources = Box::leak(Box::new(pair_sources("")));
    let v2: &'static MemorySources = Box::leak(Box::new(
        MemorySources::new()
            .with_package("relay", &RELAY.replace("st.heard = warm", "st.heard = warm + 1.0"))
            .with_package("relay2", &RELAY.replace("Relay", "Relay2")),
    ));
    let f = fixture(base, &text, "w");
    let mut run = WorkbenchRun::start_source(
        &Source::new(base, "main.bench", &text),
        &f.composed,
        RunOptions::default(),
    )
    .unwrap_or_else(|e| panic!("{e:?}"));
    run.add_version("v2", v2);
    run.run_until(s(2, 1));
    let composed = fixture(v2, &text, "w").composed;
    assert_eq!(
        run.rebuild_now_in("v2", &text, &composed).expect("takes"),
        Taken::InPlace
    );
    assert_eq!(run.part("a").expect("a").revision(), 2);
    assert_eq!(run.part("c").expect("c").revision(), 2);
    assert_eq!(run.part("b").expect("b").revision(), 1);
}

const PADS_U: &str = r#"bench 1
use "view" { Node, View, el, text }
// héllo wörld ✓ — non-ASCII before every decl
record Level { value: f64 in 0...1 }

export builder Pads {
  label: String = "",
}

record State {
  n: int,
}

pub language Pads {
  fn init(p: Pads) -> State { return State(n: 0) }
  fn step(st: inout State, p: Pads, nudge: [Level max 4]) {
    for l in nudge {
      st.n += 1
    }
  }
  fn text(st: State, p: Pads) -> String { return "é {p.label} n={st.n}" }
}

/// Nudge — ✓ ünï
pub ui Pads {
  /// Nudge — é
  control nudge = .number(look: .slider)
}
// trailing — ✓
"#;

const PADS_E: &str = "bench 1
use \"workbench\" { Workbench }
use \"pads\" { Pads }
let left = Pads().label(\"left\")
pub let w = Workbench()
  .part(left)
  .clock(.none)
  .show(left)
";

/// A package with non-ASCII text around its `ui` block: the key's `ui` cut stays on character boundaries.
#[test]
fn a_ui_edit_of_a_package_with_non_ascii_text_restarts_nothing() {
    let base: &'static MemorySources = Box::leak(Box::new(MemorySources::new().with_package("pads", PADS_U)));
    let edited = PADS_U.replace(".number(look: .slider)", ".number(look: .knob)");
    let v2: &'static MemorySources = Box::leak(Box::new(MemorySources::new().with_package("pads", &edited)));
    let f = fixture(base, PADS_E, "w");
    let mut run = WorkbenchRun::start_source(
        &Source::new(base, "main.bench", PADS_E),
        &f.composed,
        RunOptions::default(),
    )
    .unwrap_or_else(|e| panic!("{e:?}"));
    run.add_version("v2", v2);
    run.run_until(s(1, 1));
    let composed = fixture(v2, PADS_E, "w").composed;
    assert_eq!(
        run.rebuild_now_in("v2", PADS_E, &composed).expect("takes it"),
        Taken::InPlace
    );
    assert_eq!(run.part("left").expect("a part").revision(), 1);
}
