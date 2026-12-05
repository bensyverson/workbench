//! The stage 2 forms a package's hooks use, one small workbench each (the legs of
//! `parity_packages.rs` use the others): a builder's function-valued field called as `p.<f>(..)`
//! (a closure-union case per Program), the Program's name (`p.name`), `inout` state
//! on a step with a port, and what is refused and why. Every run is on both engines.

#[path = "package_common/mod.rs"]
mod package_common;

use bench_rt::{Outcome, Val};
use package_common::*;
use std::rc::Rc;

const SYNTH: &str = "name Op
union Mod { route(from: Op, to: Op, depth: f64 = 0.5), mute(op: Op), solo(Op) }
union Problem { silent(at: Site), loud(ratio: f64, at: Site) }
record State { level: f64, steps: int }
pub builder Patch {
  title: String,
  gain: f64 = 0.5,
  note: String?,
  op: [Op: f64],
  tag: [String],
  mod: [Mod],
  curve: (f64) -> f64,
  steps: int = 1,
}
pub language Patch {
  fn check(p: Patch) -> [Problem] {
    var found: [Problem] = []
    if p.op.count == 0 { found.push(.silent(at: site(p))) }
    return found
  }
  fn describe(e: Problem) -> Report {
    return match e {
      .silent(at) => Report(message: \"no operators\", at: at)
      .loud(ratio, at) => Report(level: .warning, message: \"ratio {ratio} is loud\", at: at)
    }
  }
  fn init(p: Patch) -> State { return State(level: p.gain, steps: 0) }
  fn step(st: inout State, p: Patch, nudge: [f64 max 4]) {
    for n in nudge {
      st.level = p.curve(st.level + n)
      st.steps += p.steps
    }
    st.level = p.curve(st.level)
  }
  fn text(st: State, p: Patch) -> String { return \"{p.name} {p.title}: {st.level} after {st.steps} ({p.op.count} ops, {p.mod.count} mods)\" }
}
";

const PROGRAMS: &str = "use \"synth.bench\" { Patch }
pub let bell = Patch()
  .title(\"bell\")
  .op(car, 1.0)
  .mute(car)
  .op(mod1, 3.5)
  .route(from: mod1, to: car)
  .curve((x) => x * 2.0)
pub let chime = Patch()
  .title(\"chime\")
  .steps(3)
  .op(a, 2.0)
  .curve((x) => if x > 100.0 { 100.0 } else { x + 1.5 })
";

fn rig(program: &str) -> Rig {
    let mut r = Rig::source(PROGRAMS, &[("synth.bench", SYNTH)]);
    r.name = program.to_string();
    r
}

fn script(program: &str) -> Vec<String> {
    let mut rig = rig(program);
    let p = rig.p();
    let init = rig.run("init", vec![p.clone()]);
    let Outcome::Value(mut st) = init.outcome else {
        panic!("init failed")
    };
    let mut texts = Vec::new();
    for nudge in [vec![], vec![0.25, -3.0], vec![f64::NAN], vec![1e300, 2.0, 7.5, 9.0]] {
        let events = Val::List(Rc::new(nudge.into_iter().map(Val::F64).collect()));
        let r = rig.run("step", vec![st.clone(), p.clone(), events]);
        st = r.inouts.into_iter().next().expect("state");
        let t = rig.run("text", vec![st.clone(), p.clone()]);
        let Outcome::Value(Val::Str(t)) = &t.outcome else {
            panic!("text failed")
        };
        texts.push(t.to_string());
    }
    texts
}

#[test]
fn a_function_field_called_as_p_f_is_the_programs_lambda() {
    let bell = script("bell");
    let chime = script("chime");
    // Each Program's own lambda ran, and `p.name` is the Program's name.
    assert_eq!(bell[0], "bell bell: 1 after 0 (2 ops, 2 mods)", "x * 2.0 of 0.5");
    assert_eq!(chime[0], "chime chime: 2 after 0 (1 ops, 0 mods)", "x + 1.5 of 0.5");
    assert_ne!(bell[1], chime[1]);
}

/// A function field is a closure union over the lambdas the constants hold, so `p` is a plain
/// parameter: a hook lowers with no Program named (the union has no case when no constant
/// holds a lambda), and the Program is found only for the value a host passes.
#[test]
fn a_function_field_lowers_without_a_program() {
    let rig = rig("bell");
    let p = bench_ir::lower(rig.ck, &["step"]).expect("p is a parameter, not a Program");
    assert!(bench_ir::verify(&p).is_empty());
}

#[test]
fn a_function_field_is_not_a_value_a_hook_may_read_in_other_ways() {
    // The text hook reads no function field and lowers without a Program, as before.
    let rig = rig("bell");
    assert!(bench_ir::lower(rig.ck, &["text"]).is_ok());
}

// ---- names ----

const VOICES: &str = "name Voice
record State { n: int }
pub builder Choir { voice: [new Voice] }
pub language Choir {
  fn init(p: Choir) -> State { return State(n: p.voice.count) }
  fn step(st: inout State, p: Choir, hear: [String max 2]) {
    for h in hear {
      let v = Voice(h)
      if v != none { st.n += 1 }
    }
  }
  fn text(st: State, p: Choir) -> String { return \"{p.voice.map((v) => String(v)).join(\",\")} {st.n}\" }
}
";

#[test]
fn names_a_program_declares_read_as_text_but_have_no_text_lookup() {
    let mut rig = Rig::source(
        "use \"choir.bench\" { Choir }\npub let c = Choir().voice(alto).voice(bass)\n",
        &[("choir.bench", VOICES)],
    );
    let p = rig.p();
    // Names read and show as their text.
    rig.run("init", vec![p.clone()]);
    let st = Val::Record(Rc::new(bench_rt::value::Rec {
        decl: match rig.ck.types.kind(rig.param_ty("text", 0)) {
            bench_check::TyKind::Record(d) => *d,
            other => panic!("{other:?}"),
        },
        index: 0,
        fields: vec![Val::Int(2)],
    }));
    let t = rig.run("text", vec![st, p]);
    assert!(format!("{:?}", t.outcome).contains("alto,bass 2"), "{:?}", t.outcome);
    // `Voice(<text>)` looks the text up among the names each Program declared at build: refused.
    let e = rig
        .lowering("step")
        .clone()
        .expect_err("a Program's names are not data");
    assert!(!e.internal && e.message.contains("kind a Program declares"), "{e}");
}

// ---- Param: a record holding its value ([settle.param-call]) ----
// A Program's param is read in the Program's own lambdas (`drive.value`), a constant of the
// kit's `ParamF64` record there, so the lambda lowers as any other.

#[test]
fn a_param_read_in_a_programs_lambda_is_a_record_holding_its_value() {
    let programs = format!(
        "{PROGRAMS}let drive = param(0.5, in: 0...1)
pub let driven = Patch().title(\"driven\").op(a, 1.0).curve((x) => x * drive.value + 0.25)
"
    );
    let mut rig = Rig::source(&programs, &[("synth.bench", SYNTH)]);
    rig.name = "driven".to_string();
    let p = rig.p();
    let Outcome::Value(mut st) = rig.run("init", vec![p.clone()]).outcome else {
        panic!("init failed")
    };
    let mut texts = Vec::new();
    for nudge in [vec![], vec![4.0, -1.0], vec![0.5]] {
        let events = Val::List(Rc::new(nudge.into_iter().map(Val::F64).collect()));
        st = rig
            .run("step", vec![st.clone(), p.clone(), events])
            .inouts
            .into_iter()
            .next()
            .expect("state");
        let t = rig.run("text", vec![st.clone(), p.clone()]);
        texts.push(format!("{:?}", t.outcome));
    }
    // 0.5 * 0.5 + 0.25: the param's starting value was read.
    assert!(texts[0].contains("driven driven: 0.5 after 0"), "{texts:?}");
}
