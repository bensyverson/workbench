//! `[str.hex]`: the hexadecimal formats print the same text on all three engines — the tree
//! walker, the IR interpreter and the compiled LIR engine (whose `format` runs through the
//! bridge, over the IR interpreter's own print) — with negative values in two's complement at
//! each type's width and zero-padded widths, at the budget and each count cut one short.

use crate::lir_common;
use crate::run_common;

use bench_rt::{Budget, Execution, Outcome, Val};
use lir_common::*;
use run_common::*;

const B: Budget = Budget {
    steps: 40_000,
    depth: 60,
    cells: 40_000,
};

/// The text `main` returns, or the run's account when it does not.
fn text(e: &Execution) -> String {
    match &e.result {
        Ok(Outcome::Value(Val::Str(s))) => s.to_string(),
        other => format!("{:?}", other),
    }
}

#[test]
fn hex_of_every_int_type_negative_and_padded_is_one_text_on_all_three_engines() {
    let src = "fn main() -> String { let a: int = -1\nlet b: u8 = 255\nlet c: u32 = 4000000000\n\
               let d: i64 = -1\nlet e: u64 = 18446744073709551615\nlet g: u8 = 15\nlet h: i16 = -1\n\
               return \"{a:x} {b:x} {c:x} {d:x} {e:x} {g:04x} {a:X} {h:016x} {e:016X}\" }";
    let full = format!("bench 1\n{src}\n");
    let c = bench_check::check_source(&full);
    assert!(c.ok(), "{src}: {:?}", c.diagnostics);
    let p = lowered(&c, "main").unwrap_or_else(|e| panic!("{src}: {e}"));
    // `int` -1 is 32 bits; the `i16` pads its two's complement `ffff` to 16 digits; `u64`'s
    // largest is sixteen `F`s, so `016X` adds none (the pad is "at least").
    let want = "ffffffff ff ee6b2800 ffffffffffffffff ffffffffffffffff 000f FFFFFFFF 000000000000ffff FFFFFFFFFFFFFFFF";
    for b in [
        B,
        Budget {
            steps: B.steps - 1,
            ..B
        },
        Budget {
            depth: B.depth - 1,
            ..B
        },
        Budget {
            cells: B.cells - 1,
            ..B
        },
    ] {
        let t = tree(&c, "main", Vec::new(), b);
        let i = ir(&c, &p, "main", Vec::new(), b);
        let l = lir_run(&c, &p, "main", Vec::new(), b).expect("compiled");
        assert_eq!(text(&t), want, "tree at {b:?}");
        assert_eq!(text(&i), want, "ir at {b:?}");
        assert_eq!(text(&l), want, "lir at {b:?}");
    }
}
