//! Printing numbers as the spec says: JavaScript's `String(x)` (`[str.shortest]`),
//! `toFixed` (`[str.fixed]`) and an integer's hex (`[str.hex]`). Rust's own `{:.n}` rounds half to even, so `to_fixed` expands the
//! float's exact value with a small big-integer type and rounds half away from zero.

/// `String(x)` for an `f64`, with Bench's words for `inf` and `nan`; `-0` prints `0`.
pub fn js_f64(x: f64) -> String {
    if let Some(s) = special(x) {
        return s;
    }
    layout(x < 0.0, &shortest(x.abs()))
}

/// Rust's shortest round-trip digits of `a` (`d.ddde-x`), with ECMAScript's tie rule: when two
/// decimals of that length are equally near, the even one (Rust's formatter takes the upper).
/// Formatting the exact value to the same length rounds a tie to even, so use it when it
/// reads back as `a`.
fn shortest(a: f64) -> String {
    let sci = format!("{a:e}");
    let digits = sci
        .split_once('e')
        .map_or(sci.len(), |(m, _)| m.chars().filter(|c| *c != '.').count());
    let exact = format!("{a:.*e}", digits - 1);
    if exact != sci && exact.parse::<f64>().ok() == Some(a) {
        exact
    } else {
        sci
    }
}

/// `x` is an `f32` kept in an `f64`: the shortest decimal that reads back as the same `f32`.
pub fn js_f32(x: f64) -> String {
    if let Some(s) = special(x) {
        return s;
    }
    layout(x < 0.0, &format!("{:e}", (x as f32).abs()))
}

fn special(x: f64) -> Option<String> {
    if x.is_nan() {
        Some("nan".into())
    } else if x.is_infinite() {
        Some(if x < 0.0 { "-inf" } else { "inf" }.into())
    } else if x == 0.0 {
        Some("0".into())
    } else {
        None
    }
}

/// ECMAScript's `Number::toString` layout of Rust's shortest `{:e}` text (`d.ddde-x`).
fn layout(neg: bool, sci: &str) -> String {
    let (mant, exp) = sci.split_once('e').unwrap_or((sci, "0"));
    let digits: String = mant.chars().filter(|c| *c != '.').collect();
    let n: i32 = exp.parse::<i32>().unwrap_or(0) + 1;
    let k = digits.len() as i32;
    let body = if k <= n && n <= 21 {
        format!("{digits}{}", "0".repeat((n - k) as usize))
    } else if 0 < n && n <= 21 {
        format!("{}.{}", &digits[..n as usize], &digits[n as usize..])
    } else if -6 < n && n <= 0 {
        format!("0.{}{digits}", "0".repeat((-n) as usize))
    } else {
        let e = n - 1;
        let sign = if e < 0 { '-' } else { '+' };
        let head = &digits[..1];
        let tail = &digits[1..];
        if tail.is_empty() {
            format!("{head}e{sign}{}", e.abs())
        } else {
            format!("{head}.{tail}e{sign}{}", e.abs())
        }
    };
    if neg { format!("-{body}") } else { body }
}

/// A non-negative big integer, little-endian 32-bit limbs.
struct Big(Vec<u32>);

impl Big {
    fn from_u64(v: u64) -> Big {
        Big(vec![v as u32, (v >> 32) as u32])
    }
    fn mul_small(&mut self, m: u32) {
        let mut carry = 0u64;
        for limb in &mut self.0 {
            let v = *limb as u64 * m as u64 + carry;
            *limb = v as u32;
            carry = v >> 32;
        }
        if carry > 0 {
            self.0.push(carry as u32);
        }
    }
    fn add_one(&mut self) {
        for limb in &mut self.0 {
            let (v, c) = limb.overflowing_add(1);
            *limb = v;
            if !c {
                return;
            }
        }
        self.0.push(1);
    }
    fn bit(&self, i: usize) -> bool {
        self.0.get(i / 32).is_some_and(|l| (l >> (i % 32)) & 1 == 1)
    }
    fn shl(&mut self, bits: usize) {
        let (words, rem) = (bits / 32, bits % 32);
        if rem > 0 {
            let mut carry = 0u32;
            for limb in &mut self.0 {
                let v = (*limb as u64) << rem;
                *limb = v as u32 | carry;
                carry = (v >> 32) as u32;
            }
            if carry > 0 {
                self.0.push(carry);
            }
        }
        let mut out = vec![0; words];
        out.append(&mut self.0);
        self.0 = out;
    }
    fn shr(&mut self, bits: usize) {
        let (words, rem) = (bits / 32, bits % 32);
        self.0.drain(..words.min(self.0.len()));
        if rem > 0 {
            let mut carry = 0u32;
            for limb in self.0.iter_mut().rev() {
                let v = *limb;
                *limb = (v >> rem) | carry;
                carry = v << (32 - rem);
            }
        }
    }
    fn is_zero(&self) -> bool {
        self.0.iter().all(|l| *l == 0)
    }
    fn into_decimal(mut self) -> String {
        let mut chunks: Vec<u32> = Vec::new();
        while !self.is_zero() {
            let mut rem = 0u64;
            for limb in self.0.iter_mut().rev() {
                let v = (rem << 32) | *limb as u64;
                *limb = (v / 1_000_000_000) as u32;
                rem = v % 1_000_000_000;
            }
            chunks.push(rem as u32);
        }
        let mut s = String::new();
        for (i, c) in chunks.iter().rev().enumerate() {
            if i == 0 {
                s.push_str(&c.to_string());
            } else {
                s.push_str(&format!("{c:09}"));
            }
        }
        if s.is_empty() { "0".into() } else { s }
    }
}

/// An integer with `digits` places: its own digits, then zeros. A 64-bit integer keeps every digit,
/// which `to_fixed` of its `f64` would not.
pub fn int_to_fixed(v: i128, digits: usize) -> String {
    if digits == 0 {
        v.to_string()
    } else {
        format!("{v}.{}", "0".repeat(digits))
    }
}

/// `x.toFixed(digits)`: the exact value rounded to `digits` places, a tie going away from zero;
/// a negative that rounds to zero keeps its sign. `1e21` and above print as `String(x)` does.
pub fn to_fixed(x: f64, digits: usize) -> String {
    if x.is_nan() || x.is_infinite() {
        return js_f64(x);
    }
    let neg = x < 0.0;
    let a = x.abs();
    let sign = if neg { "-" } else { "" };
    if a >= 1e21 {
        return format!("{sign}{}", js_f64(a));
    }
    let bits = a.to_bits();
    let exp = ((bits >> 52) & 0x7ff) as i32;
    let frac = bits & ((1u64 << 52) - 1);
    let (m, e) = if exp == 0 {
        (frac, -1074)
    } else {
        (frac | (1u64 << 52), exp - 1075)
    };
    let mut n = Big::from_u64(m);
    for _ in 0..digits / 9 {
        n.mul_small(1_000_000_000);
    }
    n.mul_small(10u32.pow((digits % 9) as u32));
    let q = if e >= 0 {
        n.shl(e as usize);
        n
    } else {
        let k = (-e) as usize;
        let up = n.bit(k - 1);
        n.shr(k);
        if up {
            n.add_one();
        }
        n
    };
    let mut s = q.into_decimal();
    if s.len() <= digits {
        s = format!("{}{s}", "0".repeat(digits + 1 - s.len()));
    }
    if digits == 0 {
        return format!("{sign}{s}");
    }
    let (int, frac) = s.split_at(s.len() - digits);
    format!("{sign}{int}.{frac}")
}

/// `[str.hex]`: an integer's hexadecimal text. A negative prints its two's complement at the
/// type's `width` bits; `pad` zeroes the text to at least that many digits (`0` is no padding).
pub fn to_hex(v: i128, width: u32, upper: bool, pad: usize) -> String {
    let mask = if width >= 128 { u128::MAX } else { (1u128 << width) - 1 };
    let v = (v as u128) & mask;
    let digits = if upper { format!("{v:X}") } else { format!("{v:x}") };
    if digits.len() >= pad {
        return digits;
    }
    format!("{}{digits}", "0".repeat(pad - digits.len()))
}

/// A comma every three digits of the integer part of a printed number.
pub fn group_commas(s: &str) -> String {
    let (sign, rest) = match s.strip_prefix('-') {
        Some(r) => ("-", r),
        None => ("", s),
    };
    let end = rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len());
    let (int, tail) = rest.split_at(end);
    let mut out = String::new();
    for (i, c) in int.chars().enumerate() {
        if i > 0 && (int.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    format!("{sign}{out}{tail}")
}

pub use bench_check::Format;
