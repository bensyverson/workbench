//! Number and vector functions. Every transcendental comes from `bench-math` (`[num.math-bits]`);
//! an `f32` computes in `f64` and rounds once (`[decide.math]`).

use crate::core::CoreCx;
use crate::core::CoreHost;
use crate::num::{self, f32r};
use crate::trap::R;
use crate::value::Val;
use bench_check::{FloatTy, TyId, TyKind};
use bench_math as m;
use std::rc::Rc;

/// The integer type of a number's kind (`int` when it is not one).
fn int_ty(kind: Option<&TyKind>) -> bench_check::IntTy {
    match kind {
        Some(TyKind::Int(t)) => *t,
        _ => bench_check::IntTy::Int,
    }
}

fn vec_of(n: u8, f: impl Fn(usize) -> f64) -> Val {
    Val::Vec(n, Rc::new([f(0), f(1), f(2), f(3)]))
}

fn vecf_of(n: u8, f: impl Fn(usize) -> f64) -> Val {
    Val::VecF(n, Rc::new([f(0), f(1), f(2), f(3)].map(f32r)))
}

/// `dot` on `f32` vectors: each product and each sum rounds to `f32`, left to right (`[vec.order]`).
fn dot_f32(n: u8, a: &[f64; 4], b: &[f64; 4]) -> f64 {
    (1..n as usize).fold(f32r(a[0] * b[0]), |acc, i| f32r(acc + f32r(a[i] * b[i])))
}

/// `dot`: the products added left to right (`[vec.order]`).
fn dot(n: u8, a: &[f64; 4], b: &[f64; 4]) -> f64 {
    (1..n as usize).fold(a[0] * b[0], |acc, i| acc + a[i] * b[i])
}

pub(crate) trait MathOps: CoreHost {
    #[inline(never)]
    fn core_math(&mut self, name: &str, pty: Option<TyId>, args: &mut [Val], cx: &CoreCx) -> Option<R> {
        let kind = pty.map(|t| self.kind(t));
        let f32_ty = matches!(kind, Some(TyKind::Float(FloatTy::F32)));
        let round = |x: f64| if f32_ty { f32r(x) } else { x };
        let x = args.first().map_or(f64::NAN, Val::as_f64);
        let y = args.get(1).map_or(f64::NAN, Val::as_f64);
        let float1 = |f: fn(f64) -> f64| Some(Ok(Val::F64(round(f(x)))));
        match (name, &args[0]) {
            ("f64RoundHalfEven", Val::Int(i)) => {
                return Some(Ok(Val::F64(num::int_to_f64_rounded(int_ty(kind), *i))));
            }
            ("abs", Val::Int(i)) => {
                let t = int_ty(kind);
                return Some(
                    num::int_abs(t, *i)
                        .map(Val::Int)
                        .map_err(|k| self.trap_at(cx.fid, k, cx.span)),
                );
            }
            ("min" | "max", Val::Int(a)) => {
                let (b, t) = (args[1].as_int(), int_ty(kind));
                let a_first = if name == "min" {
                    num::int_cmp(t, *a, b).is_le()
                } else {
                    num::int_cmp(t, *a, b).is_ge()
                };
                return Some(Ok(Val::Int(if a_first { *a } else { b })));
            }
            ("min" | "max", Val::F64(_)) => {
                return Some(Ok(Val::F64(if name == "min" { m::min(x, y) } else { m::max(x, y) })));
            }
            ("min" | "max", Val::List(xs)) => {
                let better = |a: &Val, b: &Val| match (a, b) {
                    (Val::F64(p), Val::F64(q)) => Val::F64(if name == "min" { m::min(*p, *q) } else { m::max(*p, *q) }),
                    _ => {
                        let t = match kind {
                            Some(TyKind::List { elem, .. }) => int_ty(Some(self.kind(*elem))),
                            _ => bench_check::IntTy::Int,
                        };
                        let ord = num::int_cmp(t, b.as_int(), a.as_int());
                        let pick_b = if name == "min" { ord.is_lt() } else { ord.is_gt() };
                        if pick_b { b.clone() } else { a.clone() }
                    }
                };
                return Some(Ok(match xs.split_first() {
                    Some((h, t)) => t.iter().fold(h.clone(), |a, b| better(&a, b)),
                    None => Val::None,
                }));
            }
            _ => {}
        }
        Some(Ok(match name {
            "abs" => return float1(m::abs),
            "floor" => return float1(m::floor),
            "ceil" => return float1(m::ceil),
            "trunc" => return float1(m::trunc),
            "sqrt" => return float1(m::sqrt),
            "exp" => return float1(m::exp),
            "log" => return float1(m::log),
            "sin" => return float1(m::sin),
            "cos" => return float1(m::cos),
            "tan" => return float1(m::tan),
            "asin" => return float1(m::asin),
            "acos" => return float1(m::acos),
            "cbrt" => return float1(m::cbrt),
            "sign" => return float1(m::sign),
            "roundHalfUp" => return float1(m::round_half_up),
            "roundHalfAway" => return float1(m::round_half_away),
            "roundHalfEven" => return float1(m::round_half_even),
            "atan2" => Val::F64(round(m::atan2(x, y))),
            "pow" => Val::F64(round(m::pow(x, y))),
            "hypot" if args.len() == 3 => Val::F64(round(m::hypot3(x, y, args[2].as_f64()))),
            "hypot" => Val::F64(round(m::hypot(x, y))),
            "mix" => match (&args[0], &args[1]) {
                (Val::VecF(n, a), Val::VecF(_, b)) => {
                    let t = args[2].as_f64();
                    vecf_of(*n, |i| a[i] + f32r(f32r(b[i] - a[i]) * t))
                }
                (Val::Vec(n, a), Val::Vec(_, b)) => {
                    let t = args[2].as_f64();
                    vec_of(*n, |i| a[i] + (b[i] - a[i]) * t)
                }
                _ => {
                    let t = args[2].as_f64();
                    Val::F64(round(x + round(round(y - x) * t)))
                }
            },
            "dot" => match (&args[0], &args[1]) {
                (Val::Vec(n, a), Val::Vec(_, b)) => Val::F64(dot(*n, a, b)),
                (Val::VecF(n, a), Val::VecF(_, b)) => Val::F64(dot_f32(*n, a, b)),
                _ => return None,
            },
            "length" => match &args[0] {
                Val::Vec(n, a) => Val::F64(m::sqrt(dot(*n, a, a))),
                Val::VecF(n, a) => Val::F64(f32r(m::sqrt(dot_f32(*n, a, a)))),
                _ => return None,
            },
            "normalize" => match &args[0] {
                Val::Vec(n, a) => {
                    let len = m::sqrt(dot(*n, a, a));
                    vec_of(*n, |i| a[i] / len)
                }
                Val::VecF(n, a) => {
                    let len = f32r(m::sqrt(dot_f32(*n, a, a)));
                    vecf_of(*n, |i| a[i] / len)
                }
                _ => return None,
            },
            "cross" => match (&args[0], &args[1]) {
                (Val::VecF(n, a), Val::VecF(_, b)) => {
                    let p = |x: f64, y: f64| f32r(x * y);
                    let c = [
                        f32r(p(a[1], b[2]) - p(a[2], b[1])),
                        f32r(p(a[2], b[0]) - p(a[0], b[2])),
                        f32r(p(a[0], b[1]) - p(a[1], b[0])),
                    ];
                    vecf_of(*n, |i| c.get(i).copied().unwrap_or(0.0))
                }
                (Val::Vec(n, a), Val::Vec(_, b)) => {
                    let c = [
                        a[1] * b[2] - a[2] * b[1],
                        a[2] * b[0] - a[0] * b[2],
                        a[0] * b[1] - a[1] * b[0],
                    ];
                    vec_of(*n, |i| c.get(i).copied().unwrap_or(0.0))
                }
                _ => return None,
            },
            _ => {
                return Some(Err(self.internal(cx.fid, cx.span)));
            }
        }))
    }
}

impl<T: CoreHost> MathOps for T {}
