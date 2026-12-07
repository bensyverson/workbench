//! The gaps pkg63 left in actions (leaf 6lrRmc): a Step action's work record starts from its defaults, an action's edits
//! that leave a text that does not build are refused before they land, every action call has a bounded budget, the file's
//! media type reaches the download, and the PEG playground's export (the dogfood's kept leg) runs.

use wb_core::actions::{Edit, Gives, Step};
use wb_core::live::Live;

const LENS: &str = include_str!("../../../../examples/lens-bench-live/lens.bench");

/// Lens Bench with `records` declared above its builder and `actions` as the head of its `ui` block.
pub(crate) fn lens_with(records: &str, actions: &str) -> String {
    let text = LENS.replacen("pub ui Lens {\n", &format!("pub ui Lens {{\n{actions}\n"), 1);
    let text = text.replacen("{ Node, Box,", "{ Gives, Step, edit, Node, Box,", 1);
    text.replacen("pub builder Lens {", &format!("{records}\npub builder Lens {{"), 1)
}

fn open(records: &str, actions: &str) -> Live {
    Live::open("lens.bench", &lens_with(records, actions))
        .expect("opens")
        .expect("has views")
}

/// What a first slice found in the work record: progress 0.25 when it was every default, 0.75 when not.
const CHECK_DEFAULTS: &str = "
  /// Defaults
  action defaults(st: State, p: Lens, w: inout Work) -> Step {
    if w.n == 7 && w.name == \"x\" && w.inner.k == 5 && w.inner.tags.count == 0 && w.flag && w.ratio == 0.5 {
      return .more(progress: 0.25)
    }
    return .more(progress: 0.75)
  }
";

#[test]
fn the_first_slice_gets_every_default_of_the_work_record_nested_records_too() {
    let records = "record Inner { k: int = 5, tags: [String] = [] }
record Work { n: int = 7, name: String = \"x\", inner: Inner = Inner(), flag: bool = true, ratio: f64 = 0.5 }";
    let mut l = open(records, CHECK_DEFAULTS);
    let (step, work) = l.action_slice("defaults", None).expect("first slice");
    assert_eq!(step, Step::More(0.25), "the record started from its defaults");
    assert!(work.is_some());
}

#[test]
fn a_work_record_with_a_field_that_has_no_default_is_refused_when_the_text_opens_the_checker_names_it() {
    let records = "record Work { n: int }";
    let actions = "
  /// Bad work
  action bad(st: State, p: Lens, w: inout Work) -> Step {
    w.n += 1
    return .more(progress: 0.5)
  }
";
    // the checker refuses it (the run-time message in `Inner::action_slice` is the backstop for a text it let through)
    let Err(e) = Live::open("lens.bench", &lens_with(records, actions)) else {
        panic!("opened")
    };
    assert!(e.contains("A084"), "{e}");
}

#[test]
fn an_optional_field_of_the_work_record_starts_empty_and_a_defaulted_one_after_the_first_slice_is_kept() {
    let records = "record Work { found: int? = none, n: int = 0 }";
    let actions = "
  /// Keeps
  action keeps(st: State, p: Lens, w: inout Work) -> Step {
    w.n += 1
    if w.n < 3 { return .more(progress: 0.5) }
    return .finished(gives: .nothing(why: \"n is {w.n}\"))
  }
";
    let mut l = open(records, actions);
    let (_, w) = l.action_slice("keeps", None).expect("first");
    let (_, w) = l.action_slice("keeps", w).expect("second");
    let (step, _) = l.action_slice("keeps", w).expect("third");
    assert_eq!(step, Step::Finished(Gives::Nothing("n is 3".into())));
}

fn edit_of(target: &str, value: &str) -> Edit {
    Edit {
        target: target.into(),
        value: value.into(),
    }
}

/// The address of surface 0's radius in the Program, as an action gives it.
fn radius_target() -> String {
    let text = crate::live_actions::lens_with_actions();
    let mut l = Live::open("lens.bench", &text).unwrap().unwrap();
    let w = l.action_slice("tidy", None).unwrap().1;
    let (Step::Finished(Gives::Edits(e)), _) = l.action_slice("tidy", w).unwrap() else {
        panic!("edits")
    };
    e[0].target.clone()
}

/// `text` with a `check` that refuses a radius over 100.
pub(crate) fn with_check(text: &str) -> String {
    text.replacen(
        "pub language Lens {",
        "union Problem { big(r: f64) }
pub language Lens {
  fn check(p: Lens) -> [Problem] {
    var found: [Problem] = []
    for s in p.surface { if s.radius > 100.0 { found.push(.big(r: s.radius)) } }
    return found
  }

  fn describe(e: Problem) -> Report {
    return match e { .big(r) => Report(message: \"radius {r} is too big\") }
  }
",
        1,
    )
}

#[test]
fn edits_that_leave_a_text_that_does_not_check_are_refused_whole_before_they_land() {
    let target = radius_target();
    let text = with_check(&crate::live_actions::lens_with_actions());
    let mut l = Live::open("lens.bench", &text).unwrap().unwrap();
    // the file's `check` refuses a radius over 100, which the range of the field (-500...500) does not
    let other = target.replace("surface[0]", "surface[1]");
    let both = vec![edit_of(&other, "70.5"), edit_of(&target, "300.0")];
    let refused = l.action_commit(&both).expect_err("refused whole");
    assert!(refused.iter().any(|r| r.starts_with("H012")), "{refused:?}");
    assert!(refused.iter().any(|r| r.contains("does not build")), "{refused:?}");
    // the same edit alone, in range, still lands (the check does not refuse what builds)
    assert!(l.action_commit(&[edit_of(&other, "70.5")]).is_ok());
}

/// A loop of `n` passes, which the budget of the call it runs in either allows or stops (`steps`).
fn spin(sliced: bool, n: u64) -> String {
    let body = format!("var i = 0\n    while i < {n} {{ i += 1 }}");
    if sliced {
        format!(
            "
  /// Spin
  action spin(st: State, p: Lens, w: inout Work) -> Step {{
    {body}
    return .finished(gives: .nothing(why: \"done\"))
  }}
"
        )
    } else {
        format!(
            "
  /// Spin
  action spin(st: State, p: Lens) -> Gives {{
    {body}
    return .nothing(why: \"done\")
  }}
"
        )
    }
}

const WORK: &str = "record Work { n: int = 0 }";

#[test]
fn a_slice_is_held_to_its_budget_and_the_trap_is_named_with_its_code() {
    let n = wb_core::actions::SLICE_BUDGET.steps;
    let mut l = open(WORK, &spin(true, n / 2));
    let (step, _) = l.action_slice("spin", None).expect("a slice inside its budget runs");
    assert_eq!(step, Step::Finished(Gives::Nothing("done".into())));
    let mut l = open(WORK, &spin(true, n * 2));
    let e = l.action_slice("spin", None).expect_err("past its budget");
    assert!(
        e.starts_with("H013") && e.contains("steps") && e.contains("`spin`"),
        "{e}"
    );
}

#[test]
fn a_one_call_action_is_held_to_its_own_larger_budget() {
    let (gives, slice) = (wb_core::actions::GIVES_BUDGET, wb_core::actions::SLICE_BUDGET);
    assert!(gives.steps > slice.steps, "a whole file is allowed more than one slice");
    let mut l = open("", &spin(false, slice.steps * 2));
    assert!(
        l.action_slice("spin", None).is_ok(),
        "a call the slice budget would stop runs under the one-call one"
    );
    let mut l = open("", &spin(false, gives.steps * 2));
    let e = l.action_slice("spin", None).expect_err("past its budget");
    assert!(e.starts_with("H013") && e.contains("steps"), "{e}");
}
