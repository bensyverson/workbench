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
#[ignore = "red probe: scope_of drops a package the entry reads a constant from (no part is of it), so the part keeps a stale build"]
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
