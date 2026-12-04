//! A wasm build of the library for `node scripts/parity/math-goldens.mjs
//! --wasm <file>`: one entry point per arity, with the function picked by an
//! id that must match the order of `evalFn` in that script.

// The exports are the module's whole interface, so they need `no_mangle`.
#![allow(unsafe_code, reason = "wasm exports for the parity check")]

use bench_math as m;

fn f64_of(b: u64) -> f64 {
    f64::from_bits(b)
}

#[unsafe(no_mangle)]
pub extern "C" fn call1(id: u32, x: u64) -> u64 {
    let x = f64_of(x);
    let r = match id {
        0 => m::sin(x),
        1 => m::cos(x),
        2 => m::tan(x),
        3 => m::asin(x),
        4 => m::acos(x),
        5 => m::atan(x),
        6 => m::exp(x),
        7 => m::log(x),
        8 => m::log2(x),
        9 => m::log10(x),
        10 => m::cbrt(x),
        11 => m::sqrt(x),
        12 => m::floor(x),
        13 => m::ceil(x),
        14 => m::trunc(x),
        15 => m::round_half_up(x),
        16 => m::sign(x),
        17 => m::abs(x),
        _ => f64::NAN,
    };
    r.to_bits()
}

#[unsafe(no_mangle)]
pub extern "C" fn call2(id: u32, a: u64, b: u64) -> u64 {
    let (a, b) = (f64_of(a), f64_of(b));
    let r = match id {
        18 => m::atan2(a, b),
        19 => m::pow(a, b),
        20 => m::hypot(a, b),
        21 => m::min(a, b),
        22 => m::max(a, b),
        _ => f64::NAN,
    };
    r.to_bits()
}

#[unsafe(no_mangle)]
pub extern "C" fn call3(id: u32, a: u64, b: u64, c: u64) -> u64 {
    match id {
        23 => m::hypot3(f64_of(a), f64_of(b), f64_of(c)).to_bits(),
        _ => f64::NAN.to_bits(),
    }
}
