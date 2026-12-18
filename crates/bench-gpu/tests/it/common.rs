//! Shared helpers: Bench source to IR, the lifted lambda, goldens, and running both interpreters.

use crate::lir_interp::{LirInterp, V};
use bench_check::check_source;
use bench_gpu::*;
use bench_ir::{FuncId, SrcSpan, lower as lower_ir, verify as verify_ir};
use bench_rt::{Budget, Outcome, Val};
use std::rc::Rc;

pub struct Built {
    pub text: String,
    pub prog: bench_ir::Program,
}

/// `src` (after the `bench 1` line) checked and lowered with `entries`; the IR must verify.
pub fn build(src: &str, entries: &[&str]) -> Built {
    let text = format!("bench 1\n{src}\n");
    let c = check_source(&text);
    assert!(c.ok(), "does not check: {:?}\n{text}", c.diagnostics);
    let prog = lower_ir(&c, entries).unwrap_or_else(|e| panic!("IR lowering: {e}"));
    let found = verify_ir(&prog);
    assert!(found.is_empty(), "IR verifier: {found:?}");
    Built { text, prog }
}

impl Built {
    pub fn func(&self, name: &str) -> FuncId {
        let i = self
            .prog
            .funcs
            .iter()
            .position(|f| f.name == name)
            .unwrap_or_else(|| panic!("no function {name}"));
        FuncId(i as u32)
    }

    /// The lifted lambda (the first one).
    pub fn lambda(&self) -> FuncId {
        let i = self
            .prog
            .funcs
            .iter()
            .position(|f| f.name.starts_with("lambda"))
            .expect("a lifted lambda");
        FuncId(i as u32)
    }

    pub fn entry(&self, name: &str, captures: usize) -> Entry {
        Entry {
            func: self.func(name),
            captures,
        }
    }

    pub fn module(&self, e: Entry) -> Module {
        match lower(&self.prog, e) {
            Ok(m) => m,
            Err(f) => panic!("not lowered: {f:?}"),
        }
    }

    /// The refusals of lowering `e` (a lowering that succeeds fails the test).
    pub fn refusals(&self, e: Entry) -> Vec<NotLowered> {
        match lower(&self.prog, e) {
            Err(Failure::Refused(r)) => r,
            other => panic!("expected a refusal, got {other:?}"),
        }
    }

    /// The text a span covers.
    pub fn at(&self, span: SrcSpan) -> &str {
        &self.text[span.range.start..span.range.end]
    }

    /// Runs function `f` (any function of the program) on the IR interpreter.
    pub fn ir_run(&self, f: FuncId, args: Vec<Val>) -> Val {
        let mut p = self.prog.clone();
        p.entries.push(("wb_gpu_test".to_string(), f));
        let mut it = bench_ir::interp::Interp::new(&p).expect("interp");
        match it.execute("wb_gpu_test", args, Budget::default()).result {
            Ok(Outcome::Value(v)) => v,
            other => panic!("IR run: {other:?}"),
        }
    }

    /// The module's uniform values read from the program's own constants (params).
    pub fn uniform_values(&self, m: &Module, captured: &[V]) -> Vec<V> {
        m.uniforms
            .iter()
            .map(|u| match u.source {
                UniformSource::Capture(i) => captured[i].clone(),
                UniformSource::Param(c) => match self.prog.consts[c.index()].value.as_ref() {
                    Some(bench_ir::Value::Record(fs)) => match (&fs[0], u.ty) {
                        (bench_ir::Value::F64(x), GType::F32) => V::F(*x as f32),
                        (bench_ir::Value::Int(i), GType::I32) => V::I(*i as i32),
                        other => panic!("a param holding {other:?}"),
                    },
                    other => panic!("a param constant {other:?}"),
                },
            })
            .collect()
    }
}

pub fn to_val(v: &V) -> Val {
    match v {
        V::F(x) => Val::F64(*x as f64),
        V::I(x) => Val::Int(*x as i64),
        V::U(x) => Val::Int(*x as i64),
        V::B(x) => Val::Bool(*x),
        V::Vec(cs) => {
            let mut a = [0.0f64; 4];
            for (s, c) in a.iter_mut().zip(cs) {
                *s = *c as f64;
            }
            Val::VecF(cs.len() as u8, Rc::new(a))
        }
        V::Agg(_) => panic!("an aggregate captured value is a `Val` the program built (`Built::ir_run`), not a `V`"),
        V::Words(_) => panic!("a data texture is a `Val` list the program built, not a `V`"),
        V::Tex { .. } => panic!("a picture is a `Val` the program built (`Built::ir_run`), not a `V`"),
    }
}

/// An IR value as the LIR interpreter holds it, by the shape the LIR type says.
pub fn from_val(v: &Val, ty: GType) -> V {
    match (v, ty) {
        (Val::F64(x), GType::F32) => V::F(*x as f32),
        (Val::Int(i), GType::I32) => V::I(*i as i32),
        (Val::Int(i), GType::U32) => V::U(*i as u32),
        (Val::Bool(b), GType::Bool) => V::B(*b),
        (Val::VecF(n, a), GType::Vec(_)) => V::Vec(a[..*n as usize].iter().map(|x| *x as f32).collect()),
        other => panic!("{other:?}"),
    }
}

/// Runs the entry on both interpreters and asserts the results agree bit for bit.
pub fn agree(b: &Built, m: &Module, e: Entry, captured: &[V], pixel: &[V], what: &str) {
    let lir = LirInterp {
        module: m,
        uniforms: b.uniform_values(m, captured),
    };
    let got = lir.run(m.funcs.len() - 1, pixel.to_vec());
    let mut args: Vec<Val> = captured.iter().map(to_val).collect();
    args.extend(pixel.iter().map(to_val));
    let want = from_val(&b.ir_run(e.func, args), m.entry().unwrap().ret);
    assert!(got.same(&want), "{what}: LIR {got:?} vs IR {want:?}");
}

/// Compares `text` with `tests/golden/<name>`; `BLESS=1` rewrites it.
pub fn golden(name: &str, text: &str) {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/golden")
        .join(name);
    if std::env::var_os("BLESS").is_some() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, text).unwrap();
        return;
    }
    let want = std::fs::read_to_string(&path).unwrap_or_else(|_| panic!("no golden {name}; run with BLESS=1"));
    assert_eq!(text, want, "golden {name} differs (BLESS=1 rewrites it)");
}
