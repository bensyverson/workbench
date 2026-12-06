//! What a value a layout passes in may be, and how numbers and values are written into messages.

use wb_base::json::number_text;
use wb_base::{Value, canonical};

/// The most a size, a gap or a side of a cell may be, in px: sums of much larger ones stop being numbers.
pub const MOST: f64 = 1e6;

/// Deeper than any send a person writes.
const DEPTH: usize = 100;

/// A number as JavaScript's `String(n)` writes it: `-0` is `0`.
pub fn num(n: f64) -> String {
    if n == 0.0 { "0".into() } else { number_text(n) }
}

/// `Math.round`: halves go up.
pub fn round(x: f64) -> f64 {
    let f = x.floor();
    if x - f >= 0.5 { f + 1.0 } else { f }
}

/// How deep a value may be and still be written: past it the recursion would run out of stack, which no one catches.
/// JavaScript's own limit is not a depth anyone can match, so it is in the same words past this one.
const WRITE_DEPTH: usize = 1000;

/// What a message says for a value too deep to write.
const UNWRITABLE: &str = "a value that cannot be written as JSON";

/// A value as `JSON.stringify` writes it: keys in insertion order, a number that is not finite as `null`.
pub fn stringify(v: &Value) -> String {
    let mut out = String::new();
    if write(v, 0, &mut out) { out } else { UNWRITABLE.into() }
}

/// Appends `v` to `out`; false if it is nested too deep to write.
fn write(v: &Value, depth: usize, out: &mut String) -> bool {
    match v {
        Value::Null => out.push_str("null"),
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Number(n) if n.is_finite() => out.push_str(&num(*n)),
        Value::Number(_) => out.push_str("null"),
        Value::String(_) => out.push_str(&canonical(v)),
        _ if depth >= WRITE_DEPTH => return false,
        Value::Array(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                if !write(item, depth + 1, out) {
                    return false;
                }
            }
            out.push(']');
        }
        Value::Object(m) => {
            out.push('{');
            for (i, (k, item)) in m.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                out.push_str(&canonical(&Value::String(k.clone())));
                out.push(':');
                if !write(item, depth + 1, out) {
                    return false;
                }
            }
            out.push('}');
        }
    }
    true
}

/// A value as a message quotes it; `None` is JavaScript's `undefined`.
pub fn show(v: Option<&Value>) -> String {
    match v {
        None => "undefined".into(),
        Some(Value::Number(n)) => num(*n),
        Some(v) => stringify(v),
    }
}

/// Whether it is data a send can carry: strings, finite numbers, booleans, null, and lists and objects of them.
pub fn is_data(v: &Value, depth: usize) -> bool {
    match v {
        Value::Null | Value::String(_) | Value::Bool(_) => true,
        Value::Number(n) => n.is_finite(),
        _ if depth >= DEPTH => false,
        Value::Array(items) => items.iter().all(|x| is_data(x, depth + 1)),
        Value::Object(m) => m.values().all(|x| is_data(x, depth + 1)),
    }
}

pub fn is_record(v: &Value) -> bool {
    matches!(v, Value::Object(_))
}

/// A size: pixels, `"fit"`, `"fill"` or `{ fill: <weight> }`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Size {
    Px(f64),
    Fit,
    Fill,
    Weight(f64),
}

impl Size {
    /// The size a value says, if it is one; sizes above `MOST` and weights at or under 0 are not.
    pub fn from_value(v: &Value) -> Option<Size> {
        match v {
            Value::Number(n) if (0.0..=MOST).contains(n) => Some(Size::Px(*n)),
            Value::String(s) if s == "fit" => Some(Size::Fit),
            Value::String(s) if s == "fill" => Some(Size::Fill),
            Value::Object(m) if m.len() == 1 => match m.get("fill") {
                Some(Value::Number(w)) if *w > 0.0 && *w <= MOST => Some(Size::Weight(*w)),
                _ => None,
            },
            _ => None,
        }
    }

    pub fn to_value(self) -> Value {
        match self {
            Size::Px(n) => Value::Number(n),
            Size::Fit => Value::string("fit"),
            Size::Fill => Value::string("fill"),
            Size::Weight(w) => Value::object([("fill", Value::Number(w))]),
        }
    }

    /// The weight of a fill size, 0 for any other.
    pub fn weight(self) -> f64 {
        match self {
            Size::Fill => 1.0,
            Size::Weight(w) => w,
            _ => 0.0,
        }
    }
}
