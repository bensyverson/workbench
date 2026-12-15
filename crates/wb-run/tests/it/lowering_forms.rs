//! Every form of `tests/lowering_fixtures` runs on the IR interpreter, the LIR interpreter and the
//! C engine (none falls back) and gives the tree's record, at the default budget and at each cut one.

use crate::common::c_backend;
use crate::lowering_fixtures::{FIXTURES, Fixture};
use crate::parity::{Host, Script, same_on_all};

use bench_check::Checked;
use wb_run::EngineKind;

const OTHERS: [EngineKind; 3] = [EngineKind::Ir, EngineKind::Lir, EngineKind::C];

fn hold(name: &str) {
    let f: &Fixture = FIXTURES.iter().find(|f| f.name == name).expect("the fixture");
    let ck: &'static Checked = Box::leak(Box::new(bench_check::check_source(f.source)));
    assert!(ck.ok(), "{name} does not check: {:?}", ck.diagnostics);
    for &program in f.programs {
        let script = Script {
            program,
            inputs: Vec::new(),
            until: (2, 1),
        };
        let host = Host {
            others: &OTHERS,
            compiler: None,
            c: Some(c_backend()),
        };
        same_on_all(host, ck, &script).unwrap_or_else(|e| panic!("{name}: {e}"));
    }
}

#[test]
fn an_optional_function_field_call_lowers() {
    hold("optional-call");
}

#[test]
fn a_function_value_made_at_run_time_lowers() {
    hold("runtime-values");
}

#[test]
fn a_core_function_held_in_data_and_a_changed_builder_lower() {
    hold("held-and-changed");
}

#[test]
fn the_list_functions_on_bytes_lower() {
    hold("bytes");
}

#[test]
fn a_tuple_let_assigned_later_lowers() {
    hold("late-tuple");
}
