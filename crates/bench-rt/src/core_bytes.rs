//! `Bytes`: the list functions over packed bytes (`[decide.bytes-lists]`) and the byte accessors
//! (`[decide.bytes-accessors]`). Cells are one per 16 bytes an operation makes, rounded up
//! (`bytes_cells`); an accessor, `fill` and `copy` change or read bytes and make none.

use crate::core::{CoreCx, CoreHost};
use crate::core_list::ListOps;
use crate::trap::{R, TrapKind};
use crate::value::{Val, bytes_cells};
use bench_check::FileId;
use std::rc::Rc;
use wb_base::Span;

/// What an accessor reads or writes: one number in a fixed width.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Num {
    U16,
    U32,
    I32,
    F32,
    F64,
}

impl Num {
    fn size(self) -> usize {
        match self {
            Num::U16 => 2,
            Num::U32 | Num::I32 | Num::F32 => 4,
            Num::F64 => 8,
        }
    }
}

/// An accessor's name, as `(number, big-endian, setter)`: `u16le`, `f64be`, `setU32le` ...
fn accessor(name: &str) -> Option<(Num, bool, bool)> {
    let (setter, base) = match name.strip_prefix("set") {
        Some(r) if r.starts_with(|c: char| c.is_ascii_uppercase()) => (true, r.to_ascii_lowercase()),
        _ => (false, name.to_string()),
    };
    let (head, big) = match (base.strip_suffix("le"), base.strip_suffix("be")) {
        (Some(h), _) => (h, false),
        (_, Some(h)) => (h, true),
        _ => return None,
    };
    let num = match head {
        "u16" => Num::U16,
        "u32" => Num::U32,
        "i32" => Num::I32,
        "f32" => Num::F32,
        "f64" => Num::F64,
        _ => return None,
    };
    Some((num, big, setter))
}

/// The value of the `n` bytes `b` as `num`, in the order `big` says.
fn read_num(num: Num, big: bool, b: &[u8]) -> Val {
    let mut a = [0u8; 8];
    a[..b.len()].copy_from_slice(b);
    if big {
        a[..b.len()].reverse();
    }
    match num {
        Num::U16 => Val::Int(i64::from(u16::from_le_bytes([a[0], a[1]]))),
        Num::U32 => Val::Int(i64::from(u32::from_le_bytes([a[0], a[1], a[2], a[3]]))),
        Num::I32 => Val::Int(i64::from(i32::from_le_bytes([a[0], a[1], a[2], a[3]]))),
        Num::F32 => Val::F64(f64::from(f32::from_le_bytes([a[0], a[1], a[2], a[3]]))),
        Num::F64 => Val::F64(f64::from_le_bytes(a)),
    }
}

/// The bytes of `v` as `num`, in the order `big` says.
fn write_num(num: Num, big: bool, v: &Val) -> Vec<u8> {
    let mut out = match num {
        Num::U16 => (v.as_int() as u16).to_le_bytes().to_vec(),
        Num::U32 => (v.as_int() as u32).to_le_bytes().to_vec(),
        Num::I32 => (v.as_int() as i32).to_le_bytes().to_vec(),
        Num::F32 => (v.as_f64() as f32).to_le_bytes().to_vec(),
        Num::F64 => v.as_f64().to_le_bytes().to_vec(),
    };
    if big {
        out.reverse();
    }
    out
}

/// `f32` bits to the number (the `f32le` body's helper, `core_bodies.bench`).
pub fn f32_from_bits(bits: u32) -> f64 {
    f64::from(f32::from_bits(bits))
}

/// An `f64` from its low and high 32 bits.
pub fn f64_from_bits(lo: u32, hi: u32) -> f64 {
    f64::from_bits(u64::from(lo) | (u64::from(hi) << 32))
}

/// An `f32`'s bits.
pub fn f32_bits(x: f64) -> u32 {
    (x as f32).to_bits()
}

/// An `f64`'s low (`false`) or high (`true`) 32 bits.
pub fn f64_half(x: f64, high: bool) -> u32 {
    let b = x.to_bits();
    if high { (b >> 32) as u32 } else { b as u32 }
}

/// `Bytes(count: <n>)`: `n` zero bytes (none for a negative count), charged before they are made.
pub fn zeroed<H: CoreHost>(h: &mut H, n: i64, fid: FileId, span: Span) -> R {
    let n = n.max(0) as usize;
    h.charge(bytes_cells(n), fid, span)?;
    Ok(Val::bytes(vec![0; n]))
}

pub(crate) trait BytesOps: CoreHost + ListOps {
    /// A function whose first argument is a `Bytes`; `None` for a name that is none of its.
    #[inline(never)]
    fn core_bytes(&mut self, name: &str, args: &mut [Val], cx: &CoreCx) -> Option<R> {
        if let Some((num, big, setter)) = accessor(name) {
            return Some(self.accessor(num, big, setter, args, cx));
        }
        if matches!(
            name,
            "push" | "swapAt" | "truncate" | "removeFirst" | "removeLast" | "fill" | "copy"
        ) {
            return Some(self.change_bytes(name, args, cx));
        }
        let Val::Bytes(bytes) = &args[0] else { return None };
        let bytes = bytes.clone();
        let rest: Vec<Val> = args[1..].to_vec();
        let arg = |i: usize| i.checked_sub(1).and_then(|k| rest.get(k)).cloned().unwrap_or(Val::Unit);
        let r: R = (|| {
            Ok(match name {
                "slice" => {
                    let n = bytes.len();
                    let a = (arg(1).as_int().max(0) as usize).min(n);
                    let b = match rest.get(1) {
                        Some(v) => (v.as_int().max(0) as usize).min(n),
                        None => n,
                    };
                    self.charge(bytes_cells(b.saturating_sub(a)), cx.fid, cx.span)?;
                    Val::bytes(if b <= a { Vec::new() } else { bytes[a..b].to_vec() })
                }
                "reversed" => {
                    self.charge(bytes_cells(bytes.len()), cx.fid, cx.span)?;
                    Val::bytes(bytes.iter().rev().copied().collect())
                }
                "get" => Val::opt(
                    usize::try_from(arg(1).as_int())
                        .ok()
                        .and_then(|i| bytes.get(i))
                        .map(|b| Val::Int(i64::from(*b))),
                ),
                "min" => Val::opt(bytes.iter().min().map(|b| Val::Int(i64::from(*b)))),
                "max" => Val::opt(bytes.iter().max().map(|b| Val::Int(i64::from(*b)))),
                "contains" | "indexOf" | "lastIndexOf" => {
                    let x = arg(1).as_int();
                    let is = |b: &u8| i64::from(*b) == x;
                    match name {
                        "contains" => Val::Bool(bytes.iter().any(is)),
                        "indexOf" => bytes.iter().position(is).map_or(Val::None, |i| Val::Int(i as i64)),
                        _ => bytes.iter().rposition(is).map_or(Val::None, |i| Val::Int(i as i64)),
                    }
                }
                "startsWith" => {
                    let ys = arg(1).to_items();
                    let at = arg(2).as_int().max(0) as usize;
                    Val::Bool(
                        at <= bytes.len()
                            && bytes.len() - at >= ys.len()
                            && bytes[at..at + ys.len()]
                                .iter()
                                .zip(&ys)
                                .all(|(p, q)| i64::from(*p) == q.as_int()),
                    )
                }
                "filter" => {
                    let f = arg(1);
                    let mut out = Vec::new();
                    for b in bytes.iter() {
                        if self.call_value(&f, vec![Val::Int(i64::from(*b))], cx.site())?.as_bool() {
                            out.push(*b);
                        }
                    }
                    self.charge(bytes_cells(out.len()), cx.fid, cx.span)?;
                    Val::bytes(out)
                }
                "sorted" => {
                    let f = arg(1);
                    let items: Vec<Val> = bytes.iter().map(|b| Val::Int(i64::from(*b))).collect();
                    self.charge(bytes_cells(items.len()), cx.fid, cx.span)?;
                    let sorted = self.merge_sort(items, &f, cx)?;
                    Val::bytes(sorted.iter().map(|v| v.as_int() as u8).collect())
                }
                // The rest read the items as a list of `u8` values and give no `Bytes`.
                _ => {
                    let xs = Rc::new(Val::Bytes(bytes.clone()).to_items());
                    return self
                        .list_fn(name, args, xs, cx)
                        .unwrap_or(Err(self.internal(cx.fid, cx.span)));
                }
            })
        })();
        Some(r)
    }

    fn index_trap(&self, cx: &CoreCx) -> crate::trap::Flow {
        self.trap_at(cx.fid, TrapKind::Index, cx.span)
    }

    /// `<b>.u32le(<at>)`, `<b>.setU32le(<at>, <v>)` ...: `at` counts bytes; a read or write that
    /// does not lie wholly inside the bytes traps `index`.
    fn accessor(&mut self, num: Num, big: bool, setter: bool, args: &mut [Val], cx: &CoreCx) -> R {
        let at = args.get(1).map_or(0, Val::as_int);
        let len = args[0].as_bytes().len();
        let n = num.size();
        if at < 0 || (at as usize) > len || len - (at as usize) < n {
            return Err(self.index_trap(cx));
        }
        let at = at as usize;
        if !setter {
            return Ok(read_num(num, big, &args[0].as_bytes()[at..at + n]));
        }
        let new = write_num(num, big, &args[2]);
        let Val::Bytes(b) = &mut args[0] else {
            return Err(self.internal(cx.fid, cx.span));
        };
        Rc::make_mut(b)[at..at + n].copy_from_slice(&new);
        Ok(Val::Unit)
    }

    /// The changing functions on a `Bytes` moved out of its place: changed in place.
    fn change_bytes(&mut self, name: &str, args: &mut [Val], cx: &CoreCx) -> R {
        let rest: Vec<Val> = args[1..].to_vec();
        let oob = |s: &Self| s.index_trap(cx);
        let Val::Bytes(b) = &mut args[0] else {
            return Err(self.internal(cx.fid, cx.span));
        };
        let items = Rc::make_mut(b);
        match name {
            "push" => {
                let made = rest.len();
                items.extend(rest.iter().map(|v| v.as_int() as u8));
                self.charge(bytes_cells(made), cx.fid, cx.span)?;
                Ok(Val::Unit)
            }
            "swapAt" => {
                let (i, j) = (rest[0].as_int(), rest[1].as_int());
                let n = items.len() as i64;
                if i < 0 || j < 0 || i >= n || j >= n {
                    return Err(oob(self));
                }
                items.swap(i as usize, j as usize);
                Ok(Val::Unit)
            }
            "truncate" => {
                items.truncate(rest[0].as_int().max(0) as usize);
                Ok(Val::Unit)
            }
            "removeFirst" if !items.is_empty() => Ok(Val::Int(i64::from(items.remove(0)))),
            "removeLast" if !items.is_empty() => Ok(Val::Int(items.pop().map_or(0, i64::from))),
            "fill" => {
                let from = rest.get(1).map_or(0, Val::as_int);
                let to = match rest.get(2) {
                    Some(Val::None) | None => items.len() as i64,
                    Some(v) => v.as_int(),
                };
                if from < 0 || from > to || to > items.len() as i64 {
                    return Err(oob(self));
                }
                items[from as usize..to as usize].fill(rest[0].as_int() as u8);
                Ok(Val::Unit)
            }
            "copy" => {
                let src = rest[0].as_bytes();
                let at = rest.get(1).map_or(0, Val::as_int);
                if at < 0 || (at as usize) > items.len() || items.len() - (at as usize) < src.len() {
                    return Err(oob(self));
                }
                items[at as usize..at as usize + src.len()].copy_from_slice(src);
                Ok(Val::Unit)
            }
            _ => Err(oob(self)),
        }
    }
}

impl<T: CoreHost> BytesOps for T {}
