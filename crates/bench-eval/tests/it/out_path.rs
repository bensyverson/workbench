//! `out <port> = <path>` (MODULES.md `[port.out-path]`): a state field read from a path of the state. Reading it
//! gives the path's value as it is now, so it follows the steps; the JSON form of the state carries it too.

use crate::build_common;

use build_common::outcome;

const STATE: &str = "record Osc { level: f64 }
record St { osc: Osc, n: int, out gain = osc.level }
pub builder B { t: [int] }
pub language B {
  fn init(p: B) -> St { return St(osc: Osc(level: 0.5), n: 0) }
  fn step(st: inout St, p: B) {
    st.n += 1
    st.osc.level += 1.0
  }
";

#[test]
fn a_derived_field_reads_its_path_and_follows_the_steps() {
    let src = format!("{STATE}  fn text(st: St, p: B) -> String {{ return \"{{st.gain}} {{st.n}}\" }}\n}}");
    let r = outcome(&format!("{src}\npub let p = B().t(1)"), &[]);
    assert_eq!(r, "text:3.5 3", "{r}");
}

#[test]
fn a_derived_field_in_the_json_of_the_state() {
    use bench_eval::json::val_to_json;
    let src =
        format!("{STATE}}}\nfn snapshot() -> St {{ return St(osc: Osc(level: 0.5), n: 0) }}\npub let p = B().t(1)");
    let ck = bench_check::check_source(&format!("bench 1\n{src}\n"));
    assert!(ck.ok(), "{:?}", ck.codes());
    let ck = Box::leak(Box::new(ck));
    let built = bench_eval::Program::build(ck, bench_eval::Budget::default()).expect("builds");
    let mut program = built.program;
    let ty = program.signature("snapshot").expect("snapshot").ret;
    let Ok(bench_eval::Outcome::Value(st)) = program.call("snapshot", Vec::new()) else {
        panic!("snapshot failed")
    };
    let j = val_to_json(ck, ty, &st).expect("json");
    assert!(
        wb_base::canonical(&j).contains("\"gain\":0.5"),
        "{}",
        wb_base::canonical(&j)
    );
}

#[test]
fn a_derived_field_shows_its_value() {
    // `Val::show` reads the stored fields, so a derived field must be filled in the stored record.
    let src = format!(
        "{STATE}}}\nfn main() -> St {{
  var a = St(osc: Osc(level: 1.0), n: 0)
  a.osc.level = 3.0
  return a
}}\npub let p = B().t(1)"
    );
    let r = outcome(&src, &[]);
    assert_eq!(r, "{{3}, 0, 3}");
}

#[test]
fn a_derived_field_follows_a_with_and_an_inout_write() {
    let src = format!(
        "{STATE}}}\nfn bump(o: inout Osc) {{ o.level += 1.0 }}\nfn main() -> [St] {{
  var a = St(osc: Osc(level: 1.0), n: 0)
  bump(&a.osc)
  let b = a.with(osc: Osc(level: 9.0))
  var l = [a, b]
  l[0].osc.level = 5.0
  return l
}}\npub let p = B().t(1)"
    );
    let r = outcome(&src, &[]);
    assert_eq!(r, "[{{5}, 0, 5}, {{9}, 0, 9}]");
}
