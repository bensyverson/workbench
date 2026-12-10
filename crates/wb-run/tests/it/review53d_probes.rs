//! Reviewer probes (rev53d) for commits e675c070, a45e9976, 6a33636c, 190456c5.
use crate::common;
use bench_check::{Checked, DeclInfo, FileId, TyId, check_source};
use wb_run::seam::{Side, compare};

fn param_ty(ck: &Checked, f: &str) -> TyId {
    let file = ck.file(FileId(0));
    let index = file
        .parsed
        .file
        .decls
        .iter()
        .position(|d| matches!(d, bench_syntax::ast::Decl::Fn(x) if x.head.name == f))
        .unwrap_or_else(|| panic!("no function {f}"));
    let d = bench_check::DeclRef {
        file: FileId(0),
        index: index as u32,
    };
    match ck.decl(d) {
        Some(DeclInfo::Fn(sig)) => sig.params[0].ty,
        _ => panic!("not a function"),
    }
}

/// Two chains of `n` records, each holding the next: the types are deep, no value is.
fn chains(n: usize) -> String {
    let mut src = String::new();
    for p in ["A", "B"] {
        for i in 0..n {
            if i + 1 < n {
                src.push_str(&format!("record {p}{i} {{ v: int, next: {p}{} }}\n", i + 1));
            } else {
                src.push_str(&format!("record {p}{i} {{ v: int }}\n"));
            }
        }
    }
    src.push_str("fn fa(x: A0) -> int { return 0 }\nfn fb(x: B0) -> int { return 0 }\n");
    src
}

fn deep_compare(n: usize) {
    let text = format!("bench 1\n{}\n", chains(n));
    let ck = check_source(&text);
    assert!(ck.ok(), "the checker refuses depth {n}");
    let (a, b) = (Side::new(&ck, param_ty(&ck, "fa")), Side::new(&ck, param_ty(&ck, "fb")));
    let ms = compare(a, b);
    if n <= 250 {
        assert!(ms.is_empty(), "{ms:?}");
    } else {
        assert!(
            !ms.is_empty() && ms.iter().all(|m| m.code == "S211"),
            "{} mismatches",
            ms.len()
        );
    }
}

fn small_stack(n: usize) {
    std::thread::Builder::new()
        .stack_size(2 << 20)
        .spawn(move || deep_compare(n))
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn probe_compare_deep_type_chain_250() {
    small_stack(250);
}

/// Five seconds of a debug build's work; the 250-deep chain above is the fast suite's sample.
#[test]
#[ignore = "prerelease"]
fn probe_compare_deep_type_chain_2000() {
    small_stack(2000);
}

// ---- timeline: a value default that reads a param, across rewinds ---------------------------

use common::{checked, json, s};
use wb_run::{Input, Later, Run, RunOptions, Seconds};

const DEFAULT_PROGRAM: &str = r#"
union Edit { add(n: int), reset }
let boost = param(10, in: 0...100)
pub builder B { x: int = 0 }
record State { total: int = 0, last: int = 0 }
pub language B {
  fn clock(p: B) -> Clock { return .tick(seconds: 0.25) }
  fn init(p: B) -> State { return State() }
  fn step(st: inout State, p: B, edits: [Edit max 2], level: int = boost.value * 2) {
    st.last = level
    for e in edits {
      match e {
        .add(n) => { st.total += n + level }
        .reset => { st.total = 0 }
      }
    }
  }
}
pub let b = B()
"#;

fn th(run: &Run) -> Vec<(Seconds, [u8; 32])> {
    run.hashes()
        .iter()
        .map(|h| (h.t, h.hash.expect("hashed every step")))
        .collect()
}

fn ms(n: i64) -> Seconds {
    Seconds::new(n, 1000).unwrap()
}

fn script(run: &mut Run) {
    run.input(Input::event(ms(300), "add", json(r#"{"n": 1}"#))).unwrap();
    run.input(Input::param(ms(600), "boost", json("50"))).unwrap();
    run.input(Input::event(ms(600), "add", json(r#"{"n": 2}"#))).unwrap();
    run.input(Input::value(ms(900), "level", json("7"))).unwrap();
    run.input(Input::param(ms(1200), "boost", json("3"))).unwrap();
    run.input(Input::event(ms(1300), "add", json(r#"{"n": 4}"#))).unwrap();
}

// ---- build keys ----------------------------------------------------------------------------

use bench_check::{MemorySources, check};
use wb_run::{Boundary, Build, BuildEvent, BuildSpec, EventNote, RecordingSources, next_revision, why};

fn build_of(text: &str, spec_pkgs: &[(&str, &str)]) -> Build {
    let m = MemorySources::new();
    let rec = RecordingSources::new(&m);
    let _ck = check("main.bench", text, &rec);
    let mut spec = BuildSpec::new("b", "main.bench", text);
    for (k, v) in spec_pkgs {
        spec.packages.insert((*k).into(), (*v).into());
    }
    Build::new(&spec, &rec.reads())
}

#[test]
fn probe_why_names_a_package_key_that_is_not_ascii_without_panicking() {
    let a = build_of("bench 1\n", &[("geo", "sha256-aéééé")]);
    let b = build_of("bench 1\n", &[("geo", "sha256-bééééé")]);
    let rev = next_revision(None, &a.key);
    let e = BuildEvent::new(
        "b",
        Boundary {
            after: None,
            before: Seconds::ZERO,
        },
        (&rev, &a),
        &b,
        true,
        EventNote::default(),
    );
    let _ = why(&[e], Some("b"), None);
}

#[test]
fn probe_build_decls_do_not_panic_on_hostile_text() {
    let base = "bench 1\n// héllo ✓\nrecord É { é: int }\n/* ✓ */ pub builder B { x: int = 0 }\n// tail ✓\nfn f() -> int { return 1 }\n";
    let chars: Vec<char> = base.chars().collect();
    for cut in 0..=chars.len() {
        let t: String = chars[..cut].iter().collect();
        let _ = build_of(&t, &[]);
        let t2: String = chars[cut..].iter().collect();
        let _ = build_of(&t2, &[]);
        let mut d = chars.clone();
        d.remove(cut.min(chars.len() - 1));
        let _ = build_of(&d.iter().collect::<String>(), &[]);
    }
    for t in [
        "",
        "\u{feff}bench 1",
        "\r\n\r\n",
        "bench 1\n\u{0}\u{0}",
        "bench 1\nuse \"é\"\nfile x: [String: int] = \"é/*.json\"",
    ] {
        let _ = build_of(t, &[]);
    }
}

#[test]
fn probe_keep_history_interleaves_with_a_new_input_at_the_same_stamp() {
    for clock in ["tick", "demand"] {
        let src = DEFAULT_PROGRAM.replace(
            "return .tick(seconds: 0.25)",
            if clock == "tick" {
                "return .tick(seconds: 0.25)"
            } else {
                "return .demand"
            },
        );
        for every in [Seconds::ZERO, ms(250), ms(1000)] {
            for back in [0, 100, 250, 299, 300, 500, 599] {
                let mut r = Run::start(
                    checked(&src),
                    "b",
                    RunOptions {
                        checkpoint_every: every,
                        ..RunOptions::default()
                    },
                )
                .unwrap();
                script(&mut r);
                r.run_until(s(2, 1)).unwrap();
                let total_inputs = r.log().inputs.len();
                r.rewind(ms(back), Later::Keep).unwrap();
                // a new input at the stamp of a held one, and one at an earlier held stamp
                r.input(Input::event(ms(600), "add", json(r#"{"n": 9}"#))).unwrap();
                r.input(Input::event(ms(700), "reset", json("null"))).unwrap();
                // forward by single steps, then chunks, then another rewind inside
                for _ in 0..3 {
                    let _ = r.step().unwrap();
                }
                r.rewind(ms(650), Later::Keep).unwrap();
                r.run_until(s(3, 1)).unwrap();
                assert_eq!(r.log().inputs.len(), total_inputs + 2, "{clock} {every:?} {back}");
                let rec = r.record();
                let again = wb_run::replay(checked(&src), &rec, Default::default()).unwrap();
                assert!(
                    again.diverged.is_none(),
                    "{clock} {every:?} {back}: {:?}",
                    again.diverged
                );
                assert_eq!(th(&again.run), th(&r), "{clock} {every:?} {back}");
                assert_eq!(again.run.emitted().len(), r.emitted().len());
            }
        }
    }
}

/// Every rewind target `step` ms apart, from 0 to 2000, under each checkpoint spacing and each `Later`.
fn a_default_reading_a_param_survives_every_rewind_target(step: usize) {
    for every in [Seconds::ZERO, ms(250), ms(1000)] {
        let start = || {
            Run::start(
                checked(DEFAULT_PROGRAM),
                "b",
                RunOptions {
                    checkpoint_every: every,
                    ..RunOptions::default()
                },
            )
            .unwrap()
        };
        let mut a = start();
        script(&mut a);
        a.run_until(s(2, 1)).unwrap();
        let want = th(&a);
        let state = wb_base::canonical(&a.state_json());
        for k in (0..=2000).step_by(step) {
            for later in [Later::Keep, Later::Drop] {
                let mut r = start();
                script(&mut r);
                r.run_until(s(2, 1)).unwrap();
                r.rewind(ms(k), later).unwrap();
                if later == Later::Drop {
                    for i in a.log().inputs.iter().filter(|i| i.t > ms(k)) {
                        r.input(i.clone()).unwrap();
                    }
                }
                r.run_until(s(2, 1)).unwrap();
                assert_eq!(th(&r), want, "every {every:?} back to {k} ms {later:?}");
                assert_eq!(wb_base::canonical(&r.state_json()), state);
                assert_eq!(r.emitted().len(), a.emitted().len());
            }
        }
    }
}

/// The fast suite's sample of the sweep below: a target every 211 ms.
#[test]
fn a_sample_of_the_rewind_targets_keeps_a_default_reading_a_param() {
    a_default_reading_a_param_survives_every_rewind_target(211);
}

#[test]
#[ignore = "prerelease"]
fn probe_default_reading_a_param_survives_every_rewind_target() {
    a_default_reading_a_param_survives_every_rewind_target(7);
}
