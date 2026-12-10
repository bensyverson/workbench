//! Review revC84's differential probe of a composed part's key (`build_key::entry_of`, leaf `joJ8zm`): a part whose key a
//! mutated text leaves as it was must behave as a fresh run of the mutated text would. Every number of a text with
//! helpers, a record, a union, defaults and shared lets is changed in turn; where a part's key is unchanged, its
//! init hash and what it does with the same inputs must be unchanged too (else the key missed a read).

use crate::composed::*;
use bench_check::MemorySources;
use wb_run::{Input, RunOptions, Source};

fn sources() -> &'static MemorySources {
    Box::leak(Box::new(
        MemorySources::new()
            .with_package("lensbench", LENSBENCH)
            .with_package("scene", SCENE),
    ))
}

fn base() -> String {
    let added = "\n// What the parts read beside their literals.\n\
        enum Side { near, far }\n\
        union Pick { by(k: f64), none }\n\
        record Inner { side: Side = .near, k: f64 = 1.0 }\n\
        record Outer { inner: Inner = Inner(), w: f64 = 2.0 }\n\
        fn half(x: f64) -> f64 { return x * 0.5 }\n\
        fn reach(o: Outer = Outer(), d: f64 = half(3.0)) -> f64 {\n  if o.inner.side == .near { return d * o.inner.k }\n  return d + o.w\n}\n\
        fn choose(p: Pick) -> f64 {\n  match p {\n    .by(k) => { return k * 4.0 }\n    .none => { return 5.0 }\n  }\n}\n\
        let spot: Outer = Outer(w: 3.0)\n\
        let one: f64 = 1.0\n\
        let two: f64 = one + 1.0\n\
        let unused: f64 = 9.0\n\
        let usedByDesign: f64 = choose(.by(k: 0.25))\n\n// The lens.";
    CAMERA
        .replacen("\n// The lens.", added, 1)
        .replacen(".eye(0.5)", ".eye(half(1.0))", 1)
        .replacen(
            ".shape(x: 0.0, y: 0, z: 1.5, size: 0.3)",
            ".shape(x: 0.0, y: 0, z: reach(spot), size: 0.3 * two)",
            1,
        )
        .replacen(
            ".surface(radius: 0, t: 0, index: 1)",
            ".surface(radius: 0, t: 0, index: one + usedByDesign)",
            1,
        )
}

/// Every text with one number of `text` changed (not those in a `//` comment line or in an identifier).
fn mutants(text: &str) -> Vec<String> {
    let b: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    let mut in_comment = false;
    while i < b.len() {
        let c = b[i];
        if c == '\n' {
            in_comment = false;
        }
        if c == '/' && b.get(i + 1) == Some(&'/') {
            in_comment = true;
        }
        let prev_ident = i > 0 && (b[i - 1].is_alphanumeric() || b[i - 1] == '_');
        if !in_comment && c.is_ascii_digit() && !prev_ident {
            let mut j = i;
            while j < b.len() && b[j].is_ascii_digit() {
                j += 1;
            }
            let mut float = false;
            if b.get(j) == Some(&'.') && b.get(j + 1).is_some_and(|d| d.is_ascii_digit()) {
                float = true;
                j += 1;
                while j < b.len() && b[j].is_ascii_digit() {
                    j += 1;
                }
            }
            let lit: String = b[i..j].iter().collect();
            let new = if float {
                format!("{}", lit.parse::<f64>().unwrap() * 1.37 + 0.11)
            } else {
                format!("{}", lit.parse::<i64>().unwrap() + 1)
            };
            let mut t: String = b[..i].iter().collect();
            t.push_str(&new);
            t.extend(b[j..].iter());
            out.push(t);
            i = j;
            continue;
        }
        i += 1;
    }
    out
}

/// The part `part` of `text` as a run of its own (a part's behavior with the wires taken away, so one part's edit
/// cannot show in another's), keyed as a composed part is; `None` when the text does not check, compose or build.
fn start(text: &str, part: &str) -> Option<wb_run::Run<'static>> {
    let text: &'static str = Box::leak(text.to_string().into_boxed_str());
    let ck = bench_check::check("main.bench", text, sources());
    if !ck.ok() {
        return None;
    }
    let mut built = bench_eval::Program::build(&ck, bench_eval::Budget::default()).ok()?;
    let c = wb_workbench::compose(&ck, &mut built.program, "camera");
    c.record?;
    drop(built);
    let parts = ["design".to_string(), "stage".to_string()];
    let package = if part == "design" { "lensbench" } else { "scene" };
    let src = Source::new(sources(), "main.bench", text).part_of(package, &parts);
    wb_run::Run::start_source(&src, part, RunOptions::default()).ok()
}

/// What a part does over a fixed script: its init hash, its state and each step's hash.
fn behavior(run: &mut wb_run::Run<'static>, part: &str) -> String {
    let mut seen = String::new();
    if part == "stage" {
        // each tap picks the shape nearest sideways and asks to focus on its depth; the lens makes blur read every depth
        for (i, x) in [0.0, 0.25, 0.5, 0.75, 1.0].iter().enumerate() {
            let lens = format!(
                r#"{{"focal": 50.0, "aperture": 1.2, "focus": {}, "sensor": 36.0}}"#,
                0.5 + i as f64
            );
            run.input(Input::event(s(i as i64 + 1, 2), "lens", json(&lens))).ok();
            run.input(Input::event(
                s(i as i64 + 1, 2),
                "tap",
                json(&format!(r#"{{"x": {x}}}"#)),
            ))
            .ok();
            let _ = run.run_until(s(i as i64 + 1, 1));
            seen.push_str(&format!("{:?} {:?};", run.state_json(), run.emitted().len()));
        }
        seen.push_str(&format!(
            "{:?}",
            run.emitted()
                .iter()
                .map(|e| format!("{:?}", e.record))
                .collect::<Vec<_>>()
        ));
        seen.push_str(&format!("{:?}", run.text()));
    }
    let _ = run.run_until(s(9, 1));
    format!(
        "{} {:?} {:?} {seen} {:?}",
        wb_run::hex(&run.init_hash()),
        run.hashes(),
        run.state_json(),
        run.outputs()
    )
}

#[test]
fn a_part_whose_key_a_number_edit_leaves_behaves_as_a_fresh_run_of_the_edit() {
    let base = base();
    let mut seen = 0;
    let mut kept = 0;
    for m in mutants(&base) {
        for p in ["design", "stage"] {
            let Some(mut old) = start(&base, p) else {
                panic!("the base does not start")
            };
            let Some(mut new) = start(&m, p) else { continue };
            seen += 1;
            if old.build_key() == new.build_key() {
                kept += 1;
                let (a, b) = (behavior(&mut old, p), behavior(&mut new, p));
                let at = base.chars().zip(m.chars()).position(|(x, y)| x != y).unwrap_or(0);
                assert_eq!(
                    a,
                    b,
                    "part {p} keeps its key across an edit that changes what it does; near: {:?}",
                    &m[at.saturating_sub(40)..(at + 20).min(m.len())]
                );
            }
        }
    }
    assert!(
        seen > 40 && kept > 10,
        "the probe covers edits: {seen} started, {kept} kept"
    );
}
