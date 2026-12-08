//! The core's higher-order functions as Bench (`core_bodies.bench`): `map`, `filter`, `flatMap`,
//! `reduce`, `any`, `all`, `find`, `findIndex`, `sorted`, `List` and `unwrap`. They are checked as
//! an ordinary file, lowered like your code (one copy per type arguments and function shapes),
//! and uncounted: the lambda they call is charged, their own loops are not. A failing lambda
//! makes the copy fail with the lambda's failure (`hof.rs`), which Bench itself cannot say.

use bench_check::{Checked, check_source};
use std::rc::Rc;

/// The source of the bodies.
pub const SOURCE: &str = include_str!("core_bodies.bench");

/// The checked bodies. A body that does not check is a kit bug, caught by the tests.
pub fn checked() -> Checked {
    check_source(&format!("bench 1\n{SOURCE}"))
}

thread_local! {
    /// The bodies checked once: every lowering reads them, and they never change.
    static SHARED: Rc<Checked> = Rc::new(checked());
}

/// The checked bodies, the one check every lowering on this thread shares.
pub fn shared() -> Rc<Checked> {
    SHARED.with(Rc::clone)
}

/// The core-table name a body implements: `hof_map` is `map`; `hof_unwrap2` and `hof_unwrapElse2`
/// are `unwrap`; `hof_merge_sort` is a helper of `sorted`, no entry of its own.
pub fn core_name(body: &str) -> Option<&str> {
    let n = body.strip_prefix("hof_")?;
    if n.starts_with("unwrap") {
        return Some("unwrap");
    }
    // `Bytes` overloads: another row of the table than the generic list form the test compares.
    if n == "merge_sort" || n.ends_with("_bytes") {
        return None;
    }
    Some(n)
}
