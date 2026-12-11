//! Target profiles (`bench_ir::profile`): what a target supplies, emulates and lacks, and the one
//! check over a function value or a Program's hooks. The `gpu` profile is the slot check's (its own
//! tests, `gpu_slots.rs`, hold every code); these hold the profile type, `f32` and the other targets.

use crate::run_common::*;
use bench_ir::profile::{Emulated, LimitKind, Limits, R_MEMORY, check_memory};
use bench_ir::{Need, Profile, Severity, SrcSpan, check_hooks, needs_of, profile, profiles};

/// A Program whose hooks use text, a `while`, an `f64` and a trapping `+`.
const LOGGER: &str = "record State { n: int, label: String, total: f64 }\n\
pub builder Logger { gain: f64 in 0.0...2.0 = 1.0 }\n\
fn bump(n: int) -> int { return n + 1 }\n\
fn weigh(x: f64) -> f64 { return x * 2.0 }\n\
pub language Logger {\n\
  fn init(p: Logger) -> State { return State(n: 0, label: \"log\", total: 0.0) }\n\
  fn step(st: inout State, p: Logger) {\n\
    var i = 0\n\
    while i < 3 { i = i +% 1 }\n\
    st.n = bump(st.n)\n\
    st.total = weigh(p.gain)\n\
  }\n\
}\n\
pub let logger = Logger()\n";

fn lowered_logger() -> (bench_check::Checked, bench_ir::Program) {
    let c = checked(LOGGER);
    let p = bench_ir::lower_program(&c, "logger", &["init", "step"]).expect("lowers");
    (c, p)
}

/// A target that runs everything but `f64` in software and has no text.
static SOFT_F64: Profile = Profile {
    name: "softf64",
    subject: "A Program on `softf64`",
    supplies: &[
        Need::F32,
        Need::Heap,
        Need::Loop,
        Need::Recursion,
        Need::Trap,
        Need::Fail,
        Need::SmallInt,
        Need::WideInt,
        Need::FloatRem,
        Need::Saturating,
    ],
    emulates: &[Emulated {
        need: Need::F64,
        cost: "about 200 instructions an operation",
    }],
    tip: |need, _| (need == Need::Text).then_some("Keep text off the device: use numbers."),
    limits: Limits::NONE,
};

#[test]
fn the_kit_has_three_profiles_found_by_name() {
    let names: Vec<&str> = profiles().iter().map(|p| p.name).collect();
    assert_eq!(names, ["full", "gpu", "esp32-c3"]);
    assert_eq!(profile("gpu").map(|p| p.name), Some("gpu"));
    assert_eq!(profile("full").map(|p| p.name), Some("full"));
    assert!(profile("esp32").is_none());
}

#[test]
fn full_supplies_every_need_and_gpu_only_f32() {
    let full = profile("full").unwrap();
    for n in Need::ALL {
        assert!(full.supplies.contains(&n), "{n:?}");
    }
    assert!(full.emulates.is_empty());
    let gpu = profile("gpu").unwrap();
    assert_eq!(gpu.supplies, [Need::F32]);
    assert!(gpu.emulates.is_empty());
}

#[test]
fn f32_is_any_float_at_all() {
    let needs = |src: &str| -> Vec<Need> {
        let c = checked(src);
        let p = lowered(&c, "main").expect("lowers");
        needs_of(&p, p.entries[0].1).into_iter().map(|n| n.need).collect()
    };
    assert!(needs("fn main() -> f32 { return 1.5 }").contains(&Need::F32));
    assert!(needs("fn main() -> vec2f { return vec2f(1.0, 2.0) }").contains(&Need::F32));
    // an `f64` is a float too, and also needs `f64`
    let n = needs("fn main() -> f64 { return 1.5 }");
    assert!(n.contains(&Need::F32) && n.contains(&Need::F64), "{n:?}");
    assert!(!needs("fn main() -> int { return 1 }").contains(&Need::F32));
}

#[test]
fn full_refuses_nothing_and_warns_nothing() {
    let (c, p) = lowered_logger();
    let f = check_hooks(&c, &p, profile("full").unwrap());
    assert!(f.is_empty(), "{f:#?}");
}

#[test]
fn gpu_over_hooks_refuses_each_need_with_its_r_code_span_and_chain() {
    let (c, p) = lowered_logger();
    let f = check_hooks(&c, &p, profile("gpu").unwrap());
    let text = &c.files[0].text;
    let at = |s: &bench_ir::ProfileFinding| text[s.span.range.start..s.span.range.end].to_string();
    let has = |code: &str, need: Need| f.iter().find(|s| s.code == code && s.need == Some(need));
    let r001 = has("R001", Need::F64).unwrap_or_else(|| panic!("{f:#?}"));
    assert_eq!(r001.severity, Severity::Error);
    assert!(!at(r001).is_empty());
    let text_need = has("R002", Need::Text).unwrap_or_else(|| panic!("{f:#?}"));
    assert!(at(text_need).contains("String") || at(text_need).contains("\"log\""));
    let lp = has("R002", Need::Loop).unwrap_or_else(|| panic!("{f:#?}"));
    assert!(at(lp).starts_with("while"), "{}", at(lp));
    let trap = has("R007", Need::Trap).unwrap_or_else(|| panic!("{f:#?}"));
    assert_eq!(trap.via, ["bump"], "{trap:#?}");
    assert!(at(trap).contains("n + 1"), "{}", at(trap));
    // the message names the target and the tip comes from the profile
    assert!(r001.message.contains("`gpu` target"), "{}", r001.message);
    assert!(r001.tip.contains("f32"), "{}", r001.tip);
}

#[test]
fn a_need_the_profile_emulates_is_a_warning_r010_with_cause_and_cost() {
    let (c, p) = lowered_logger();
    let f = check_hooks(&c, &p, &SOFT_F64);
    let w: Vec<_> = f.iter().filter(|s| s.code == "R010").collect();
    assert_eq!(w.len(), 1, "{f:#?}");
    assert_eq!(w[0].severity, Severity::Warning);
    assert_eq!(w[0].need, Some(Need::F64));
    assert!(w[0].message.contains("f64"), "{}", w[0].message);
    assert!(w[0].message.contains("slowly"), "{}", w[0].message);
    assert!(w[0].message.contains("softf64"), "{}", w[0].message);
    assert!(
        w[0].message.contains("about 200 instructions an operation"),
        "the cost: {}",
        w[0].message
    );
    assert!(w[0].span.range.end > w[0].span.range.start);
    // the same Program's text is lacking: an error, with the profile's tip
    let t = f.iter().find(|s| s.code == "R002").unwrap_or_else(|| panic!("{f:#?}"));
    assert_eq!(t.severity, Severity::Error);
    assert_eq!(t.tip, "Keep text off the device: use numbers.");
    // what it supplies is silent
    assert!(!f.iter().any(|s| s.need == Some(Need::Loop)), "{f:#?}");
    assert!(!f.iter().any(|s| s.need == Some(Need::Trap)), "{f:#?}");
}

#[test]
fn an_emulated_need_reached_through_a_call_names_the_chain() {
    static SOFT_TRAP: Profile = Profile {
        name: "softtrap",
        subject: "A Program on `softtrap`",
        supplies: &[
            Need::F32,
            Need::F64,
            Need::Heap,
            Need::Text,
            Need::Loop,
            Need::Recursion,
            Need::Fail,
            Need::SmallInt,
            Need::WideInt,
            Need::FloatRem,
            Need::Saturating,
        ],
        emulates: &[Emulated {
            need: Need::Trap,
            cost: "",
        }],
        tip: |_, _| None,
        limits: Limits::NONE,
    };
    let (c, p) = lowered_logger();
    let f = check_hooks(&c, &p, &SOFT_TRAP);
    let w = f.iter().find(|s| s.code == "R010").unwrap_or_else(|| panic!("{f:#?}"));
    assert_eq!(w.via, ["bump"]);
    assert!(w.message.contains("`bump`"), "{}", w.message);
}

/// A target with no float at all, emulating both: an ESP32-C3's shape.
static SOFT_FLOAT: Profile = Profile {
    name: "softfloat",
    subject: "A Program on `softfloat`",
    supplies: &[
        Need::Heap,
        Need::Text,
        Need::Loop,
        Need::Recursion,
        Need::Trap,
        Need::Fail,
        Need::SmallInt,
        Need::WideInt,
        Need::FloatRem,
        Need::Saturating,
    ],
    emulates: &[
        Emulated {
            need: Need::F32,
            cost: "",
        },
        Emulated {
            need: Need::F64,
            cost: "",
        },
    ],
    tip: |_, _| None,
    limits: Limits::NONE,
};

#[test]
fn an_f64_on_a_target_lacking_every_float_is_one_finding_not_two() {
    let (c, p) = lowered_logger();
    let found = check_hooks(&c, &p, &SOFT_FLOAT);
    let at = |n: Need| {
        found
            .iter()
            .filter(|f| f.need == Some(n))
            .map(|f| f.span)
            .collect::<Vec<_>>()
    };
    let f64s = at(Need::F64);
    assert!(!f64s.is_empty(), "{found:?}");
    for s in at(Need::F32) {
        assert!(
            !f64s.contains(&s),
            "an `f64` cause is also reported as a float: {found:?}"
        );
    }
}

fn esp32_c3() -> &'static Profile {
    profile("esp32-c3").expect("the esp32-c3 profile")
}

#[test]
fn esp32_c3_supplies_all_but_floats_and_wide_integers_which_it_emulates() {
    let p = esp32_c3();
    let emulated: Vec<Need> = p.emulates.iter().map(|e| e.need).collect();
    assert_eq!(emulated, [Need::F32, Need::F64, Need::WideInt]);
    for n in Need::ALL {
        assert_eq!(p.supplies.contains(&n), !emulated.contains(&n), "{n:?}");
    }
    // each emulated need names its measured cost (project/2026-12-10-esp32-c3-spike-findings.md)
    let cost = |n: Need| p.emulates.iter().find(|e| e.need == n).map_or("", |e| e.cost);
    assert!(cost(Need::F32).contains("71 to 340"), "{}", cost(Need::F32));
    assert!(cost(Need::F64).contains("100 to 904"), "{}", cost(Need::F64));
    assert!(
        cost(Need::F64).contains("sin") && cost(Need::F64).contains("pow"),
        "{}",
        cost(Need::F64)
    );
    assert!(cost(Need::WideInt).contains("83"), "{}", cost(Need::WideInt));
}

#[test]
fn esp32_c3_warns_for_floats_with_their_cost_and_refuses_nothing() {
    let (c, p) = lowered_logger();
    let f = check_hooks(&c, &p, esp32_c3());
    assert!(!f.is_empty(), "the logger uses an f64");
    assert!(
        f.iter().all(|x| x.code == "R010" && x.severity == Severity::Warning),
        "{f:#?}"
    );
    let w = f
        .iter()
        .find(|x| x.need == Some(Need::F64))
        .unwrap_or_else(|| panic!("{f:#?}"));
    assert!(w.message.contains("`esp32-c3` target"), "{}", w.message);
    assert!(w.message.contains("100 to 904 instructions"), "{}", w.message);
}

#[test]
fn esp32_c3_limits_memory_hard_to_the_largest_block_and_reports_its_stack() {
    let l = &esp32_c3().limits;
    let m = l.memory.expect("a memory limit");
    assert_eq!(m.bytes, 155_648);
    assert_eq!(m.kind, LimitKind::Hard);
    let s = l.stack.expect("a stack model");
    assert_eq!(s.limit.kind, LimitKind::Report);
    assert_eq!(s.limit.bytes, 32 << 10);
    // the spike's figure: depth 372 took 6,036 bytes of a task's stack
    let at = s.bytes_at(372);
    assert!((6_000..=6_400).contains(&at), "{at}");
    assert!(s.bytes_at(10) < at);
    // the other profiles hold no quantity
    assert_eq!(profile("full").unwrap().limits, Limits::NONE);
    assert_eq!(profile("gpu").unwrap().limits, Limits::NONE);
}

#[test]
fn a_run_past_a_hard_memory_limit_is_refused_r011_and_one_within_it_is_not() {
    let site = SrcSpan::new(1, 0, 0);
    let over = check_memory(esp32_c3(), 200_000, site).expect("refused");
    assert_eq!(over.code, R_MEMORY);
    assert_eq!(R_MEMORY, "R011");
    assert_eq!(over.severity, Severity::Error);
    assert_eq!(over.span, site);
    assert!(
        over.message.contains("200000") && over.message.contains("155648"),
        "{}",
        over.message
    );
    assert!(over.message.contains("`esp32-c3`"), "{}", over.message);
    assert!(!over.tip.is_empty());
    // at the limit, and under it, it fits
    assert!(check_memory(esp32_c3(), 155_648, site).is_none());
    assert!(check_memory(esp32_c3(), 9_000, site).is_none());
    // a profile with no memory limit refuses nothing
    assert!(check_memory(profile("full").unwrap(), u64::MAX, site).is_none());
}

#[test]
fn a_memory_limit_that_is_only_a_report_refuses_nothing() {
    use bench_ir::profile::Limit;
    static REPORTED: Profile = Profile {
        name: "reported",
        subject: "A Program on `reported`",
        supplies: &Need::ALL,
        emulates: &[],
        tip: |_, _| None,
        limits: Limits {
            memory: Some(Limit {
                bytes: 1000,
                kind: LimitKind::Report,
            }),
            stack: None,
        },
    };
    assert!(check_memory(&REPORTED, 1_000_000, SrcSpan::new(1, 0, 0)).is_none());
}

/// A cause in the core library has no author text: it is shown at the hook that reaches it.
#[test]
fn a_core_library_cause_in_a_hook_is_shown_at_that_hook() {
    let src = "record State { n: int }\npub builder B { k: int = 1 }\n\
pub language B {\n  fn init(p: B) -> State { return State(n: 0) }\n  \
fn step(st: inout State, p: B) { st.n = [p.k, 2].sorted((a, b) => a < b).count }\n}\npub let b = B()\n";
    let c = checked(src);
    let p = bench_ir::lower_program(&c, "b", &["init", "step"]).expect("lowers");
    let found = check_hooks(&c, &p, profile("gpu").unwrap());
    let text = &c.files[0].text;
    for f in &found {
        assert!(f.span.file.0 == 0 && f.span.range.end <= text.len(), "{f:#?}");
        let shown = &text[f.span.range.start..f.span.range.end];
        assert!(!shown.is_empty(), "shown at line 1 of the file: {f:#?}");
    }
    let looped = found
        .iter()
        .find(|f| f.need == Some(Need::Loop))
        .unwrap_or_else(|| panic!("{found:#?}"));
    let line = text[..looped.span.range.start].matches('\n').count();
    let written = text.lines().nth(line).unwrap_or_default();
    assert!(written.contains("fn step"), "{looped:#?}");
}
