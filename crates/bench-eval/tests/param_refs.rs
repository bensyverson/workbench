//! A Param read from a top-level param's `let` is a `Val::Param` reference (`[param.id]`): `.value`
//! on it reads what `set_param` last set. A write to its `value` (which the checker lets through,
//! though it refuses `.with` on the opaque `Param`) makes the local value a plain record.

use bench_check::check_source;
use bench_eval::{Budget, Outcome, ParamId, Program, Rec, Val};
use std::rc::Rc;

const HEAD: &str = "bench 1\nlet boost = param(10, in: 0...100)\nrecord Cfg { speed: Param<int>, k: int = 1 }\nlet cfg: Cfg = Cfg(speed: boost)\n";

fn run(body: &str, entry: &str, set: Option<i64>) -> String {
    let src = format!("{HEAD}{body}");
    let ck = check_source(&src);
    assert!(ck.ok(), "{:?}", ck.diagnostics);
    let mut p = Program::new(&ck, Budget::default()).unwrap();
    if let Some(n) = set {
        let d = ck.const_order[0];
        let Some(Val::Record(old)) = p.constant_value(d) else {
            panic!("boost is a Param record")
        };
        let new = Val::Record(Rc::new(Rec {
            decl: old.decl,
            index: 0,
            fields: vec![Val::Int(n)],
        }));
        assert!(p.set_param(d, new));
    }
    match p.call(entry, Vec::new()) {
        Ok(Outcome::Value(v)) => v.show(),
        other => format!("{other:?}"),
    }
}

#[test]
fn a_read_of_the_lets_name_is_a_reference_with_the_params_id() {
    let src = format!("{HEAD}fn get() -> Param<int> {{ return boost }}\n");
    let ck = check_source(&src);
    let mut p = Program::new(&ck, Budget::default()).unwrap();
    match p.call("get", Vec::new()) {
        Ok(Outcome::Value(Val::Param(id, ref copy))) => {
            assert_eq!(id, ParamId(0), "the `let`'s place in const_order");
            assert_eq!(copy.fields[0].show(), "10");
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_held_reference_reads_the_live_value() {
    assert_eq!(run("fn f() -> int { return cfg.speed.value }\n", "f", Some(42)), "42");
    assert_eq!(run("fn f() -> int { return cfg.speed.value }\n", "f", None), "10");
}

#[test]
fn a_write_to_a_held_params_value_makes_the_field_a_plain_record() {
    let body = "fn f() -> int {\n  var c = Cfg(speed: boost)\n  c.speed.value = 5\n  return c.speed.value\n}\n";
    assert_eq!(run(body, "f", Some(42)), "5");
    let body = "fn f() -> int {\n  var c = Cfg(speed: boost)\n  c.speed.value += 1\n  return c.speed.value\n}\n";
    assert_eq!(
        run(body, "f", Some(42)),
        "43",
        "a compound write starts from the live value"
    );
}

#[test]
fn equality_and_show_see_the_copy_and_show_ids_the_id() {
    let src = format!("{HEAD}fn get() -> Param<int> {{ return boost }}\n");
    let ck = check_source(&src);
    let mut p = Program::new(&ck, Budget::default()).unwrap();
    let Ok(Outcome::Value(r)) = p.call("get", Vec::new()) else {
        panic!()
    };
    let plain = p.constant_value(ck.const_order[0]).cloned().unwrap();
    assert!(
        bench_eval::val_eq(&r, &plain),
        "a reference equals the record it copied"
    );
    assert_eq!(r.show(), plain.show());
    assert_eq!(r.show_ids(), "{param#0}");
}
