//! The imports a compiled module asks of its host: `env.memory` and `env.block` (the backend defines
//! them), `env.rt_chunk`, `env.rt_beat`, `env.rt_blob_size`,
//! `env.rt_blob_copy` and bench-math's functions as `bench_math.<name>`.
//! The names are the page's (`web/compiled.js` resolves `env.<x>` to the core's export `<x>` and
//! `<module>.<x>` to `<module>_<x>`, which `wb-wasm`'s `compiled.rs` defines).

use crate::backend::Host;
use bench_wasm::engine::{blob_copy, blob_size};
use wasmi::{Caller, Linker};

type Fn1 = fn(f64) -> f64;
type Fn2 = fn(f64, f64) -> f64;

/// bench-math's one-argument functions, by their import name.
const MATH1: &[(&str, Fn1)] = &[
    ("exp", bench_math::exp),
    ("log", bench_math::log),
    ("sin", bench_math::sin),
    ("cos", bench_math::cos),
    ("tan", bench_math::tan),
    ("asin", bench_math::asin),
    ("acos", bench_math::acos),
    ("cbrt", bench_math::cbrt),
    ("sign", bench_math::sign),
    ("roundHalfUp", bench_math::round_half_up),
    ("roundHalfAway", bench_math::round_half_away),
    ("roundHalfEven", bench_math::round_half_even),
];

/// The two-argument ones. `fmod` is Rust's `%`, as the page's.
const MATH2: &[(&str, Fn2)] = &[
    ("atan2", bench_math::atan2),
    ("pow", bench_math::pow),
    ("hypot", bench_math::hypot),
    ("fmod", |x, y| x % y),
];

/// The three-argument one.
const HYPOT3: &str = "hypot3";

/// Whether the host provides `module`'s `name`, besides the memory and the block the backend defines
/// per instance: a module that imports anything else is refused as missing an import.
pub fn provides(module: &str, name: &str) -> bool {
    match module {
        "env" => matches!(
            name,
            "memory" | "block" | "rt_chunk" | "rt_beat" | "rt_blob_size" | "rt_blob_copy"
        ),
        "bench_math" => {
            name == HYPOT3 || MATH1.iter().any(|(n, _)| *n == name) || MATH2.iter().any(|(n, _)| *n == name)
        }
        _ => false,
    }
}

/// A linker holding every function the host provides.
pub fn linker(engine: &wasmi::Engine) -> Linker<Host> {
    let mut l: Linker<Host> = Linker::new(engine);
    // A name defined twice is a bug in the tables above, and a unit test of `provides` covers it, so
    // the results are not unwrapped into a panic path of the product.
    for &(name, f) in MATH1 {
        let _ = l.func_wrap("bench_math", name, move |x: f64| f(x));
    }
    for &(name, f) in MATH2 {
        let _ = l.func_wrap("bench_math", name, move |x: f64, y: f64| f(x, y));
    }
    let _ = l.func_wrap("bench_math", HYPOT3, |x: f64, y: f64, z: f64| {
        bench_math::hypot3(x, y, z)
    });
    let _ = l.func_wrap("env", "rt_chunk", |mut c: Caller<'_, Host>, min: u32| -> u32 {
        crate::backend::Be::over(&mut c).chunk_for_module(min)
    });
    let _ = l.func_wrap("env", "rt_beat", bench_rt::beat);
    let _ = l.func_wrap(
        "env",
        "rt_blob_size",
        |mut c: Caller<'_, Host>, hash: u32, len: u32| -> i32 {
            blob_size(&crate::backend::Be::over(&mut c), hash, len)
        },
    );
    let _ = l.func_wrap(
        "env",
        "rt_blob_copy",
        |mut c: Caller<'_, Host>, hash: u32, len: u32, from: u32, dst: u32, n: u32| {
            blob_copy(&mut crate::backend::Be::over(&mut c), hash, len, from, dst, n);
        },
    );
    l
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `provides` names the tables' entries and nothing else; that the linker defines each one is the
    /// integration test of every math function (`tests/it/backend.rs`), which instantiates real modules.
    #[test]
    fn provides_names_the_tables_entries_and_nothing_else() {
        for (name, _) in MATH1 {
            assert!(provides("bench_math", name), "{name}");
        }
        for (name, _) in MATH2 {
            assert!(provides("bench_math", name), "{name}");
        }
        assert!(provides("bench_math", HYPOT3) && provides("env", "rt_blob_size") && provides("env", "memory"));
        assert!(!provides("bench_math", "sinh") && !provides("env", "rt_nope") && !provides("wasi", "fd_write"));
    }
}
