//! A call the place does not offer refuses the run at its start (N026, bench/HOST.md `[host.refuse-up-front]`); a missing
//! input or effect, and a place that offers everything, start it.

use bench_check::{Checked, LanguageInfo, MemorySources, check};
use wb_host::{Capability, Def, Kind, Offered, Offers, Place};
use wb_run::{N026, Run, RunOptions};

const TICKS: &str = "bench 1
record State { n: int }
pub builder B { step: int in 1...5 = 1 }
pub language B {
  fn init(p: B) -> State { return State(n: 0) }
  fn step(st: inout State, p: B, probe: [State max 1]) { st.n += 1 }
}
pub let b = B()
";

fn uses_probe(_: &Checked, l: &LanguageInfo) -> bool {
    l.hooks
        .iter()
        .any(|h| h.name == "step" && h.sig.params.iter().any(|p| p.name == "probe"))
}

/// `Store` is a stand-in call (kind `Call`) found by a port named `probe` and offered only in the page.
fn table(kind: Kind) -> [Def; 1] {
    [Def {
        cap: Capability::Store,
        kind,
        offered: Offered {
            page: true,
            artifact: false,
            headless: false,
        },
        live: false,
        artifact: &[],
        without: "it does less",
        headless_default: "",
        find: uses_probe,
    }]
}

fn start(kind: Kind, place: Place) -> Result<(), wb_run::RunError> {
    let ck = check("main.bench", TICKS, &MemorySources::new());
    assert!(ck.ok());
    let defs = table(kind);
    let offers = Offers::with_defs(place, &defs);
    let options = RunOptions {
        offers: Some(&offers),
        ..RunOptions::default()
    };
    Run::start(&ck, "b", options).map(|_| ())
}

#[test]
fn a_place_lacking_a_call_refuses_the_run_naming_the_capability() {
    let e = start(Kind::Call, Place::Headless).expect_err("refused");
    assert_eq!(e.code, N026);
    assert!(e.message.contains("`host.store`"), "{}", e.message);
    assert!(
        e.message.contains("the page in a browser"),
        "where it is offered: {}",
        e.message
    );
}

#[test]
fn a_place_that_offers_the_call_starts_the_run() {
    start(Kind::Call, Place::Page).expect("starts");
}

#[test]
fn a_place_lacking_an_input_or_effect_still_starts_the_run() {
    start(Kind::Input, Place::Headless).expect("an input it lacks is the page's Run anyway, not a refusal");
    start(Kind::Effect, Place::Headless).expect("so is an effect");
}

#[test]
fn a_run_with_no_offers_set_starts_whatever_it_uses() {
    let ck = check("main.bench", TICKS, &MemorySources::new());
    Run::start(&ck, "b", RunOptions::default()).expect("starts");
}
