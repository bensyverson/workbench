//! Which declarations may hold a function (bench/MODULES.md `[value.holds-functions]`, leaf
//! u69LYY): a record never may, builder item or not (A032 at the record's field), while a union
//! case may, in a builder's list and outside any builder. The spec once said "a record item"
//! too; a Qwen probe found the checker never allowed it, and the spec was corrected.

use crate::common::*;
use bench_check::*;

#[test]
fn a_record_with_a_function_field_is_refused_as_a_builder_item() {
    refuses(
        "record Inner { make: (f64) -> f64 }\npub builder B { inner: Inner }\npub language B {}\n",
        codes::FN_VALUE,
    );
}

#[test]
fn a_record_with_a_function_field_is_refused_outside_a_builder_too() {
    refuses(
        "record Inner { make: (f64) -> f64 }\nfn id(r: Inner) -> int { return 0 }\n",
        codes::FN_VALUE,
    );
}

#[test]
fn a_union_case_holding_a_function_is_accepted_in_a_builder_list() {
    accepts("union U { make((f64) -> f64) }\npub builder B { step: [U] }\npub language B {}\n");
}

#[test]
fn a_union_case_holding_a_function_is_accepted_outside_a_builder() {
    accepts(
        "union U { make(fn: (f64) -> f64) }\nfn id(x: f64) -> f64 { return x }\nfn use_it() -> int {\n  let u: U = .make(fn: id)\n  return 0\n}\n",
    );
}
