//! Review probes (rev71) for the degraded answer of a param.

use crate::{ENTRY, at, named};
use bench_check::check_source;

/// A file that parses but whose fn has a refused param type is `DeclInfo::Invalid`: the answer must not claim the
/// file does not parse.
#[test]
fn a_param_of_a_file_that_parses_is_never_degraded_as_unparsed() {
    let c = check_source("bench 1\nfn f(a: Nope, b: int) -> int {\n  return b\n}\n");
    assert!(c.files[0].parsed.ok(), "the file parses");
    let a = at(&c, ENTRY, "b: int", 0, 0);
    assert!(
        a.degraded.as_deref().is_none_or(|d| !d.contains("does not parse")),
        "{:?}",
        a.degraded
    );
    let a = named(&c, "f.b").expect("answers");
    assert!(
        a.degraded.as_deref().is_none_or(|d| !d.contains("does not parse")),
        "{:?}",
        a.degraded
    );
}
