//! wb-run's parity bar through the real wasm (`tests/run_parity.test.mjs`): the scripts are
//! wb-run's own (`tests/parity/mod.rs`, included by path with the seeded scenario), run here on the
//! tree walker, the IR interpreter, the LIR interpreter and the compiled engine (this crate's
//! compiler, instantiated by the page's imports). A request names a `scenario`; a leg's files come
//! with it. The answer is `ok stopped=<n>` (how many cut runs stopped in a step), the seeded text
//! (`seeded-text`) or `DIFF <why>`.

use crate::parity::{self, Host, Script};
use crate::seeded;
use bench_check::Checked;
use bench_wasm::engine::Compiler;
use std::cell::RefCell;
use wb_base::Value;
use wb_run::{CompilerRef, EngineKind};
use wb_wasm::compiled::WasmBackend;

thread_local! {
    static COMPILER: &'static RefCell<Compiler> = Box::leak(Box::new(RefCell::new(WasmBackend::compiler())));
}

/// A program a leaf's source checks as, leaked for the run's lifetime.
fn leaked(ck: Checked) -> Result<&'static Checked, String> {
    if ck.ok() {
        Ok(Box::leak(Box::new(ck)))
    } else {
        Err(format!("DIFF the source does not check: {:?}", ck.codes()))
    }
}

fn fixture(src: &str) -> Result<&'static Checked, String> {
    leaked(bench_check::check_source(&format!("bench 1\n{src}\n")))
}

/// A build the compiler refuses (`==` on a `Param`): a run asked for the compiled engine must fall
/// back, and the check must say so.
const REFUSED: &str = r#"
pub builder B { }
record Cfg { speed: Param<f64> }
record State { out same: bool = false }
let boost = param(1.0, in: 0.0...10.0)
let cfg: Cfg = Cfg(speed: boost)
pub language B {
  fn init(p: B) -> State { return State(same: cfg.speed == boost) }
  fn text(st: State, p: B) -> String { return "{st.same}" }
}
pub let b = B()
"#;

fn engine_of(name: &str) -> Option<EngineKind> {
    Some(match name {
        "tree" => EngineKind::Tree,
        "ir" => EngineKind::Ir,
        "lir" => EngineKind::Lir,
        "wasm" => EngineKind::Wasm,
        _ => return None,
    })
}

pub fn parity_case(req: &Value) -> String {
    let compiler = COMPILER.with(|c| CompilerRef(*c));
    let text = |k: &str| req.get(k).and_then(Value::as_str);
    let Some(scenario) = text("scenario") else {
        return "DIFF the request has no scenario".into();
    };
    if scenario == "seeded-text" {
        let Some(engine) = text("engine").and_then(engine_of) else {
            return "DIFF no such engine".into();
        };
        return seeded::run_text_on(engine, Some(compiler));
    }
    if scenario == "drop-under-borrow" {
        let ck = match fixture(parity::FM_SYNTH) {
            Ok(ck) => ck,
            Err(e) => return e,
        };
        let k = COMPILER.with(|c| *c);
        return match parity::drop_under_a_borrow(k, ck, &parity::fm_synth()) {
            Ok(left) => format!("ok left={left}"),
            Err(why) => format!("DIFF {why}"),
        };
    }
    let all = [EngineKind::Ir, EngineKind::Lir, EngineKind::Wasm];
    if scenario == "rebuild-same" {
        let host = Host {
            others: &all,
            compiler: Some(compiler),
        };
        return match parity::rebuild_of_an_unchanged_program(host, EngineKind::Wasm) {
            Ok(revision) => format!("ok revision={revision}"),
            Err(why) => format!("DIFF {why}"),
        };
    }
    let (ck, script, others): (Result<&'static Checked, String>, Script, &[EngineKind]) = match scenario {
        "seeded" => (
            leaked(bench_check::check(
                "main.bench",
                seeded::SOURCE,
                &bench_check::MemorySources::new(),
            )),
            parity::seeded(),
            &all,
        ),
        "fm-voices" => (fixture(parity::FM_VOICES), parity::fm_voices(), &all),
        "fm-synth" => (fixture(parity::FM_SYNTH), parity::fm_synth(), &all),
        "refused" => (
            fixture(REFUSED),
            Script {
                program: "b",
                inputs: Vec::new(),
                until: (1, 1),
            },
            &[EngineKind::Wasm],
        ),
        "playground" | "data" => {
            let ck = crate::session::checked(req).and_then(leaked);
            let script = if scenario == "data" {
                parity::data()
            } else {
                // The leg's own name for the Program.
                match text("program") {
                    Some("lisp") => parity::playground("lisp"),
                    _ => parity::playground("playground"),
                }
            };
            (ck, script, &all)
        }
        other => return format!("DIFF no scenario {other}"),
    };
    let ck = match ck {
        Ok(ck) => ck,
        Err(e) => return e,
    };
    let host = Host {
        others,
        compiler: Some(compiler),
    };
    match parity::same_on_all(host, ck, &script) {
        Ok(stopped) => format!("ok stopped={stopped}"),
        Err(why) => format!("DIFF {why}"),
    }
}
