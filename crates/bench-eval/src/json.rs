//! The JSON form of a value is bench-rt's (`bench_rt::json`, one definition for every engine).
//! This module is that form for a `Program` host: a record field the JSON leaves out takes its
//! default, run by this interpreter.

use bench_check::{Checked, TyId};
use bench_rt::Val;
use wb_base::Value;

pub use bench_rt::json::val_to_json;

/// A value of type `ty` from JSON, or what is wrong with it and where (`$.rays[3].dir: ...`).
pub fn json_to_val(ck: &Checked, ty: TyId, j: &Value) -> Result<Val, String> {
    bench_rt::json::json_to_val(ck, ty, j, &mut |decl, e| {
        crate::run_default(ck, decl, e).map_err(|e| format!("{e:?}"))
    })
}
