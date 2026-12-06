//! An entry call may leave off trailing defaulted arguments, as bench-eval's `call` allows
//! (`wb bench run --engine ir` takes the command lines `--engine tree` does; leaf ETr1HR). The
//! defaults run before the entry's own call is charged, as in bench-eval.

use crate::run_common;

use bench_rt::{Budget, Val};
use run_common::*;

const SRC: &str = "fn k(x: int) -> int { return x + 1 }\nfn plus(a: int, b: int = k(1), c: [int] = [1, 2, 3]) -> int { return a + b + c.count }\nfn zero() -> int { return 0 }\nfn bad(a: int, d: int = 1 / zero()) -> int { return d + a }\nfn two(a: int, f: bool = true, g: String = \"s\") -> String { return \"{a}{f}{g}\" }";

/// Both engines on `entry` with `args`: the accounts must be equal.
fn same(entry: &str, args: &[Val], budget: Budget) -> String {
    let c = checked(SRC);
    let p = lowered(&c, entry).expect("lowers");
    let t = tree(&c, entry, args.to_vec(), budget);
    let i = ir(&c, &p, entry, args.to_vec(), budget);
    assert_eq!(account(&t), account(&i), "{entry} with {} arguments", args.len());
    account(&i)
}

#[test]
fn trailing_defaults_are_filled_like_bench_eval() {
    let b = Budget::default();
    let all = same("plus", &[Val::Int(5), Val::Int(7), Val::list(vec![Val::Int(1)])], b);
    assert!(all.starts_with("value 13;"), "{all}");
    let two = same("plus", &[Val::Int(5), Val::Int(7)], b);
    assert!(two.starts_with("value 15;"), "{two}");
    let one = same("plus", &[Val::Int(5)], b);
    assert!(one.starts_with("value 10;"), "{one}");
    same("two", &[Val::Int(1)], b);
    same("two", &[Val::Int(1), Val::Bool(false)], b);
}

#[test]
fn a_default_is_charged_before_the_entry_call() {
    // The default calls `k` (a step and a depth level) before `plus` is entered: one step less
    // than needed traps in the default's call, as bench-eval does.
    for steps in 0..4 {
        let b = Budget {
            steps,
            ..Budget::default()
        };
        same("plus", &[Val::Int(5)], b);
    }
}

#[test]
fn a_default_that_traps_traps_as_bench_eval_does() {
    let r = same("bad", &[Val::Int(2)], Budget::default());
    assert!(r.starts_with("trap division-by-zero"), "{r}");
}

#[test]
fn too_few_or_too_many_arguments_are_still_an_arity_error() {
    let c = checked(SRC);
    let p = lowered(&c, "plus").expect("lowers");
    for args in [vec![], vec![Val::Int(1); 4]] {
        let t = tree(&c, "plus", args.clone(), Budget::default());
        let i = ir(&c, &p, "plus", args, Budget::default());
        assert_eq!(account(&t), account(&i));
        assert!(account(&i).starts_with("error Arity"), "{}", account(&i));
    }
}

/// `verify` refuses an entry default that is not a zero-parameter function returning the
/// parameter's type, or that stands past the last parameter (V604). The IR keeps no record of
/// which parameters had a default in the source beyond `entry_defaults` itself.
#[test]
fn verify_refuses_a_bad_entry_default() {
    let c = checked(SRC);
    let p = lowered(&c, "plus").expect("lowers");
    assert!(bench_ir::verify(&p).is_empty());
    let at = p.entries.iter().position(|(n, _)| n == "plus").expect("entry");
    let entry = p.entries[at].1;
    let default_b = p.entry_defaults[at][1].expect("b has a default");
    let default_c = p.entry_defaults[at][2].expect("c has a default");
    let refused = |q: &bench_ir::Program, what: &str| {
        let found = bench_ir::verify(q);
        assert!(
            found.iter().any(|f| f.rule == bench_ir::Rule::BadEntry),
            "{what}: {found:?}"
        );
    };
    let mut q = p.clone();
    q.entry_defaults[at][1] = Some(default_c);
    refused(&q, "wrong result type");
    let mut q = p.clone();
    q.entry_defaults[at][1] = Some(entry);
    refused(&q, "has parameters");
    let mut q = p.clone();
    q.entry_defaults[at][1] = Some(bench_ir::FuncId(9999));
    refused(&q, "out of range");
    let mut q = p.clone();
    q.entry_defaults[at].push(Some(default_b));
    refused(&q, "past the last parameter");
}
