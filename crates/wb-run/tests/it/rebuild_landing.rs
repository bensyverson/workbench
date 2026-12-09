//! Leaf LiVGBC: whether an input stamped at or after a pending rebuild's stamp, which only the new build takes, can
//! reach the log. A live run judges every input against the build in force when it is made, so one only the pending
//! rebuild's build takes is refused and never logged; replay therefore never sees one, and the record needs no
//! entry for the rebuild's landing.

use crate::common::{json, s};
use crate::replay_judged::{composed, entry, ms, replay, start};
use wb_run::{Input, InputKind, Taken};

#[test]
fn a_value_only_a_pending_rebuilds_build_takes_is_refused_and_never_logged() {
    let (mut run, src) = start();
    run.run_until(ms(500));
    assert_eq!(
        run.rebuild_at(ms(1000), &entry(20), &composed(false, &entry(20))),
        Ok(Taken::InPlace)
    );
    // the rebuild is pending: the build in force still takes 0...10
    let e = run.input(Input::param(ms(1200), "g", json("15"))).unwrap_err();
    assert_eq!(e.code, "N008");
    assert!(
        run.log()
            .iter()
            .all(|i| !(i.kind == InputKind::Param && i.t == ms(1200))),
        "a refused input is not in the log"
    );
    run.input(Input::param(ms(1300), "g", json("5")))
        .expect("a value both builds take");
    run.run_until(s(2, 1));
    // once it has landed the widened range takes it, at a stamp the run has not passed
    let after = run.t().plus(wb_run::Seconds::MILLI).expect("a stamp");
    run.input(Input::param(after, "g", json("15")))
        .expect("the landed build takes it");
    run.run_until(s(3, 1));
    let r = replay(&src, &run.record()).expect("replays");
    assert!(r.diverged.is_none(), "{:?}", r.diverged);
    assert!(
        r.run.notes().is_empty(),
        "{:?}",
        r.run.notes().iter().map(|n| &n.message).collect::<Vec<_>>()
    );
    assert_eq!(r.run.param_value("b", "g"), run.param_value("b", "g"));
    assert_eq!(r.run.param_value("b", "g"), Some(15.0));
}

/// The same for the rebuild's own stamp: an input stamped there, before the rebuild lands, is judged by the old build.
#[test]
fn a_value_stamped_at_a_pending_rebuilds_own_stamp_is_judged_by_the_old_build() {
    let (mut run, _src) = start();
    run.run_until(ms(500));
    assert_eq!(
        run.rebuild_at(ms(1000), &entry(20), &composed(false, &entry(20))),
        Ok(Taken::InPlace)
    );
    let e = run.input(Input::param(ms(1000), "g", json("15"))).unwrap_err();
    assert_eq!(e.code, "N008");
}

/// rev70-replay's live case: an input accepted under the old build while a rebuild is pending, whose address the
/// new build wires. A wire is the composition, which a rebuild takes only as a new run, so no in-place rebuild puts
/// an address on a wire: the pending rebuild is `NewRun` and nothing is logged for it.
#[test]
fn a_rebuild_that_wires_an_address_is_a_new_run_not_a_pending_rebuild() {
    let unwired = entry(10).replace("  .wire(from: a.out.made, to: b.in.add)\n", "");
    let wired = entry(10);
    let mut run2 = {
        let text = crate::replay_judged::leak(unwired.clone());
        let src = wb_run::Source::new(crate::replay_judged::sources(false), "main.bench", text);
        wb_run::WorkbenchRun::start_source(&src, &composed(false, text), Default::default()).expect("starts")
    };
    run2.run_until(ms(500));
    run2.input(Input::event(ms(1200), "b.add", json("{\"n\":1}")))
        .expect("an unwired address takes the log");
    let taken = run2.rebuild_at(ms(1000), &wired, &composed(false, &wired));
    assert!(matches!(taken, Ok(Taken::NewRun(_))), "{taken:?}");
}
