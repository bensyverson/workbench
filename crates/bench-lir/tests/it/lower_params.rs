//! Live params on the LIR engine (`[param.id]`): a top-level `<param>.value` read and a Param held
//! in a constant, a local, a list, an argument or a result read what `set_param` last set, from the
//! param table the engine writes before each call; bench-eval, the IR interpreter and the LIR
//! engine agree after a set.

use crate::live_params_common;
use bench_lir::lower::LirEngine;
use bench_rt::Engine;
use live_params_common::*;

#[test]
fn every_read_of_a_param_sees_the_value_set_on_the_lir() {
    let c = checked(SRC);
    let ir = bench_ir::lower(&c, ENTRIES).unwrap();
    for (entry, before, after) in EXPECTED {
        let mut e = LirEngine::new(&ir, &[entry]).unwrap().with_checked(&c);
        assert_eq!(value(&mut e, entry, args(&c, entry)), *before, "{entry} before a set");
        set_all(&c, &mut e);
        assert_eq!(value(&mut e, entry, args(&c, entry)), *after, "{entry} after a set");
        assert_eq!(e.live_blocks(), Some(0), "{entry} leaks nothing");
    }
}

#[test]
fn the_three_engines_agree_after_a_set() {
    let c = checked(SRC);
    let ir = bench_ir::lower(&c, ENTRIES).unwrap();
    for entry in ENTRIES {
        let mut tree = bench_eval::Program::new(&c, bench_rt::Budget::default()).unwrap();
        let mut it = bench_ir::interp::Interp::new(&ir).unwrap().with_checked(&c);
        let mut lir = LirEngine::new(&ir, &[entry]).unwrap().with_checked(&c);
        let engines: [&mut dyn Engine; 3] = [&mut tree, &mut it, &mut lir];
        let mut seen = Vec::new();
        for e in engines {
            set_all(&c, e);
            seen.push(run(e, entry, args(&c, entry)));
        }
        assert_eq!(seen[0], seen[1], "{entry}: bench-eval and the IR");
        assert_eq!(seen[0], seen[2], "{entry}: bench-eval and the LIR");
    }
}

#[test]
fn a_param_set_on_the_lir_refuses_a_value_of_another_kind() {
    let c = checked(SRC);
    let ir = bench_ir::lower(&c, &["top"]).unwrap();
    let mut e = LirEngine::new(&ir, &["top"]).unwrap();
    let f = param_record(&c, 1, bench_rt::Val::F64(0.25));
    assert!(
        !e.set_param(pid(&c, "boost"), f),
        "an f64 param record for an int param"
    );
    assert!(!e.set_param(pid(&c, "cfg"), bench_rt::Val::Int(3)), "not a param");
    assert_eq!(value(&mut e, "top", Vec::new()), "10", "nothing changed");
}

#[test]
fn the_lowered_program_has_a_param_table_in_its_image() {
    let c = checked(SRC);
    let ir = bench_ir::lower(&c, &["top"]).unwrap();
    let lir = bench_lir::lower::lower(&ir, &["top"]).unwrap();
    let ids: Vec<_> = lir.params.iter().map(|p| p.id).collect();
    assert_eq!(ids, vec![pid(&c, "boost"), pid(&c, "gain")]);
}

/// `==`, a map's key and a set's member compare the copy a `Param` holds and ignore its
/// reference, which a compare of the slots would not: a list, tuple, map or record that holds one,
/// anywhere inside, is not compiled (a `contains` of one compares the copies, as bench-rt does).
#[test]
fn a_param_held_behind_a_pointer_is_not_compared_or_keyed_by_its_slots() {
    let head = "bench 1\nlet boost = param(10, in: 0...100)\nrecord Inner { speed: Param<int> }\n";
    for body in [
        "fn t() -> bool { let a = [Inner(speed: boost)]\n let b = [Inner(speed: boost)]\n return a == b }",
        "fn t() -> int { let m: [Inner: int] = [Inner(speed: boost): 1]\n return m[Inner(speed: boost)] ?? 0 }",
        "fn t() -> int { return Set([Inner(speed: boost)]).count }",
        "fn t() -> bool { let a = (Inner(speed: boost), 1)\n return a == (Inner(speed: boost), 1) }",
    ] {
        let c = bench_check::check_source(&format!("{head}{body}\n"));
        assert!(c.ok(), "{body}: {:?}", c.diagnostics);
        let ir = bench_ir::lower(&c, &["t"]).unwrap_or_else(|e| panic!("{body}: {e}"));
        match LirEngine::new(&ir, &["t"]) {
            Err(e) => assert!(e.form.contains("Param"), "{body}: {e}"),
            Ok(_) => panic!("compiled, and would compare the reference slots: {body}"),
        }
    }
}

/// `contains`, `indexOf`, `lastIndexOf` and `startsWith` on a list that holds params compare what
/// each copied and not the reference, before a set and after it.
#[test]
fn the_finds_of_a_list_of_params_compare_the_copies_as_bench_eval_does() {
    let src = format!(
        "{SRC}record Inner {{ speed: Param<int> }}
fn finds() -> (bool, int?, int?, bool, bool) {{
  let held = Inner(speed: boost)
  let xs = [held, Inner(speed: boost)]
  return (xs.contains(held), xs.indexOf(held), xs.lastIndexOf(held), xs.startsWith([held]), [cfg].contains(Cfg(speed: boost)))
}}
"
    );
    let c = checked(&src);
    let ir = bench_ir::lower(&c, &["finds"]).unwrap();
    let mut tree = bench_eval::Program::new(&c, bench_rt::Budget::default()).unwrap();
    let mut lir = LirEngine::new(&ir, &["finds"]).unwrap().with_checked(&c);
    assert_eq!(run(&mut tree, "finds", Vec::new()), run(&mut lir, "finds", Vec::new()));
    set_all(&c, &mut tree);
    set_all(&c, &mut lir);
    assert_eq!(run(&mut tree, "finds", Vec::new()), run(&mut lir, "finds", Vec::new()));
    assert_eq!(lir.live_blocks(), Some(0));
}

#[test]
fn equality_on_a_param_is_not_compiled_and_the_ir_agrees_with_bench_eval() {
    let src = format!("{SRC}fn same() -> bool {{ return cfg.speed == boost }}\n");
    let c = checked(&src);
    let ir = bench_ir::lower(&c, &["same"]).unwrap();
    match LirEngine::new(&ir, &["same"]) {
        Err(e) => assert_eq!(e.form, "== on a Param"),
        Ok(_) => panic!("`==` would compare the reference slots"),
    }
    let mut tree = bench_eval::Program::new(&c, bench_rt::Budget::default()).unwrap();
    let mut it = bench_ir::interp::Interp::new(&ir).unwrap().with_checked(&c);
    assert_eq!(value(&mut tree, "same", Vec::new()), "true");
    set_all(&c, &mut tree);
    set_all(&c, &mut it);
    assert_eq!(
        value(&mut tree, "same", Vec::new()),
        "false",
        "the copies differ after a set"
    );
    assert_eq!(run(&mut tree, "same", Vec::new()), run(&mut it, "same", Vec::new()));
}
