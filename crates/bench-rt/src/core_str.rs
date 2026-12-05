//! String functions (`[str.fn]`). Strings are counted and sliced by code point.

use crate::core::CoreCx;
use crate::core::CoreHost;
use crate::trap::R;
use crate::value::Val;
use std::rc::Rc;

/// JavaScript's `trim` set (`[decide.whitespace]`).
pub(crate) fn is_space(c: char) -> bool {
    matches!(c as u32, 0x09..=0x0d | 0x20 | 0xa0 | 0x1680 | 0x2000..=0x200a | 0x2028 | 0x2029 | 0x202f | 0x205f | 0x3000 | 0xfeff)
}

fn string(s: &str) -> Val {
    Val::Str(Rc::new(s.to_string()))
}

fn strings<'s>(parts: impl Iterator<Item = &'s str>) -> Val {
    Val::list(parts.map(string).collect())
}

/// The first `n` code points' byte length.
fn byte_at(s: &str, n: usize) -> usize {
    s.char_indices().nth(n).map_or(s.len(), |(i, _)| i)
}

/// `[decide.conversions]`: an optional sign, digits with an optional fraction (`.5` and `1.` both
/// count; at least one side of the point has a digit) and exponent, or `inf` or `nan`; nothing else.
fn parse_f64(s: &str) -> Option<f64> {
    let body = s.strip_prefix(['+', '-']).unwrap_or(s);
    if body == "inf" || body == "nan" {
        return Some(match (body, s.starts_with('-')) {
            ("nan", _) => f64::NAN,
            (_, true) => f64::NEG_INFINITY,
            _ => f64::INFINITY,
        });
    }
    let b = body.as_bytes();
    let digits = |from: usize| b[from..].iter().take_while(|c| c.is_ascii_digit()).count();
    let mut i = digits(0);
    let whole = i;
    if b.get(i) == Some(&b'.') {
        let f = digits(i + 1);
        if whole + f == 0 {
            return None;
        }
        i += 1 + f;
    } else if whole == 0 {
        return None;
    }
    if matches!(b.get(i), Some(b'e' | b'E')) {
        let mut j = i + 1;
        if matches!(b.get(j), Some(b'+' | b'-')) {
            j += 1;
        }
        let e = digits(j);
        if e == 0 {
            return None;
        }
        i = j + e;
    }
    if i != b.len() {
        return None;
    }
    s.parse::<f64>().ok()
}

fn parse_int(s: &str) -> Option<i64> {
    let body = s.strip_prefix('-').unwrap_or(s);
    if body.is_empty() || !body.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    s.parse::<i64>().ok().filter(|v| (-2147483648..=2147483647).contains(v))
}

pub(crate) trait StrOps: CoreHost {
    #[inline(never)]
    fn core_str(&mut self, name: &str, args: &mut [Val], cx: &CoreCx) -> Option<R> {
        let s = match &args[0] {
            Val::Str(s) => s.clone(),
            _ => return None,
        };
        let arg = |i: usize| args.get(i).cloned().unwrap_or(Val::Unit);
        let n = s.chars().count();
        Some(Ok(match name {
            "trim" => string(s.trim_matches(is_space)),
            "trimStart" => string(s.trim_start_matches(is_space)),
            "trimEnd" => string(s.trim_end_matches(is_space)),
            "split" => {
                let sep = arg(1);
                let sep = sep.as_str();
                if sep.is_empty() {
                    let mut buf = [0u8; 4];
                    Val::list(s.chars().map(|c| string(c.encode_utf8(&mut buf))).collect())
                } else {
                    strings(s.split(sep))
                }
            }
            "words" => strings(s.split(is_space).filter(|w| !w.is_empty())),
            "splitBefore" => {
                let test = arg(1);
                let mut pieces: Vec<String> = Vec::new();
                let mut cur = String::new();
                for c in s.chars() {
                    let cut = match self.call_value(&test, vec![Val::Char(c)], cx.site()) {
                        Ok(v) => v.as_bool(),
                        Err(e) => return Some(Err(e)),
                    };
                    if cut && !cur.is_empty() {
                        pieces.push(std::mem::take(&mut cur));
                    }
                    cur.push(c);
                }
                if !cur.is_empty() || pieces.is_empty() {
                    pieces.push(cur);
                }
                strings(pieces.iter().map(String::as_str))
            }
            "startsWith" => Val::Bool(s.starts_with(arg(1).as_str())),
            "endsWith" => Val::Bool(s.ends_with(arg(1).as_str())),
            "contains" => Val::Bool(s.contains(arg(1).as_str())),
            "replace" => {
                let (old, new) = (arg(1), arg(2));
                if old.as_str().is_empty() {
                    Val::Str(s)
                } else {
                    // The result's size is known before it is made: stop before allocating it.
                    let hits = s.matches(old.as_str()).count();
                    let made = (n - hits * old.as_str().chars().count()) + hits * new.as_str().chars().count();
                    if let Err(e) = self.guard(made, cx.fid, cx.span) {
                        return Some(Err(e));
                    }
                    string(&s.replace(old.as_str(), new.as_str()))
                }
            }
            "slice" => {
                let a = (arg(1).as_int().max(0) as usize).min(n);
                let b = match args.get(2) {
                    Some(v) => (v.as_int().max(0) as usize).min(n),
                    None => n,
                };
                if b <= a {
                    string("")
                } else {
                    string(&s[byte_at(&s, a)..byte_at(&s, b)])
                }
            }
            "indexOf" => {
                let sub = arg(1);
                match s.find(sub.as_str()) {
                    Some(i) => Val::Int(s[..i].chars().count() as i64),
                    None => Val::None,
                }
            }
            "repeat" => {
                let k = arg(1).as_int().max(0) as usize;
                // Memory is what the cell budget bounds: a string made counts by code point.
                if let Err(e) = self.charge(n.saturating_mul(k), cx.fid, cx.span) {
                    return Some(Err(e));
                }
                string(&s.repeat(k))
            }
            "toF64" => parse_f64(&s).map_or(Val::None, Val::F64),
            "toInt" => parse_int(&s).map_or(Val::None, Val::Int),
            _ => return None,
        }))
    }
}

impl<T: CoreHost> StrOps for T {}
