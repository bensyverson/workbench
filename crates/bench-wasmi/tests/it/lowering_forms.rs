//! wb-run's lowering fixtures (`wb-run/tests/lowering_fixtures`) on the compiled engine: none falls
//! back, and each record is the tree's, at the default budget and at each cut one.

use crate::lowering_fixtures::FIXTURES;
use crate::parity::{Host, Script, same_on_all};

use bench_check::Checked;
use wb_run::{CompilerRef, EngineKind};

#[test]
fn the_lowering_fixtures_give_the_trees_record_on_wasm() {
    let compiler = CompilerRef(Box::leak(Box::new(std::cell::RefCell::new(bench_wasmi::compiler()))));
    for f in FIXTURES {
        let ck: &'static Checked = Box::leak(Box::new(bench_check::check_source(f.source)));
        assert!(ck.ok(), "{} does not check: {:?}", f.name, ck.diagnostics);
        for &program in f.programs {
            let script = Script {
                program,
                inputs: Vec::new(),
                until: (2, 1),
            };
            let host = Host {
                others: &[EngineKind::Wasm],
                compiler: Some(compiler),
                c: None,
            };
            same_on_all(host, ck, &script).unwrap_or_else(|e| panic!("{}: {e}", f.name));
        }
    }
}
