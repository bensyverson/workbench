//! JSON values with insertion-ordered objects, a canonical writer and a reader.
//!
//! The canonical form is the retired JS build module's `canonical`: every object's keys sorted by UTF-16 code
//! unit, numbers spelled as JavaScript spells them, and `NaN`, `Infinity`, `-Infinity` and
//! `-0` written out. The reader accepts the same four tokens, so canonical text reads back.

use crate::omap::OrderedMap;

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    Number(f64),
    String(String),
    Array(Vec<Value>),
    /// Insertion-ordered; the canonical writer sorts, the reader keeps source order.
    Object(OrderedMap<String, Value>),
}

impl Value {
    pub fn string(s: impl Into<String>) -> Value {
        Value::String(s.into())
    }
    /// An object from entries; a repeated key keeps its first position and its last value.
    pub fn object<K: Into<String>>(entries: impl IntoIterator<Item = (K, Value)>) -> Value {
        Value::Object(entries.into_iter().map(|(k, v)| (k.into(), v)).collect())
    }
    pub fn get(&self, key: &str) -> Option<&Value> {
        match self {
            Value::Object(m) => m.get(key),
            _ => None,
        }
    }
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::String(s) => Some(s),
            _ => None,
        }
    }
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Value::Number(n) => Some(*n),
            _ => None,
        }
    }
    pub fn as_array(&self) -> Option<&[Value]> {
        match self {
            Value::Array(a) => Some(a),
            _ => None,
        }
    }
}

/// A number as JavaScript's `String(n)` spells it, except `-0`, which canonical keeps as `-0`.
pub fn number_text(n: f64) -> String {
    if n.is_nan() {
        return "NaN".into();
    }
    if n.is_infinite() {
        return if n > 0.0 { "Infinity" } else { "-Infinity" }.into();
    }
    if n == 0.0 {
        return if n.is_sign_negative() { "-0" } else { "0" }.into();
    }
    // Rust's `{:e}` gives the shortest digits that read back to the same float, which is the
    // digit string ECMAScript's Number::toString picks; only the layout differs.
    let sci = format!("{:e}", n.abs());
    let (mantissa, exp) = sci.split_once('e').expect("LowerExp has an exponent");
    let digits: String = mantissa.chars().filter(|c| *c != '.').collect();
    let exp: i32 = exp.parse().expect("exponent is an integer");
    let k = digits.len() as i32;
    let point = exp + 1;
    let mut out = String::new();
    if n < 0.0 {
        out.push('-');
    }
    if k <= point && point <= 21 {
        out.push_str(&digits);
        out.extend(std::iter::repeat_n('0', (point - k) as usize));
    } else if 0 < point && point <= 21 {
        out.push_str(&digits[..point as usize]);
        out.push('.');
        out.push_str(&digits[point as usize..]);
    } else if -6 < point && point <= 0 {
        out.push_str("0.");
        out.extend(std::iter::repeat_n('0', (-point) as usize));
        out.push_str(&digits);
    } else {
        out.push_str(&digits[..1]);
        if k > 1 {
            out.push('.');
            out.push_str(&digits[1..]);
        }
        let e = point - 1;
        out.push('e');
        out.push(if e < 0 { '-' } else { '+' });
        out.push_str(&e.abs().to_string());
    }
    out
}

/// The canonical text of a value.
pub fn canonical(v: &Value) -> String {
    let mut out = String::new();
    write(v, &mut out);
    out
}

fn write(v: &Value, out: &mut String) {
    match v {
        Value::Null => out.push_str("null"),
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Number(n) => out.push_str(&number_text(*n)),
        Value::String(s) => write_string(s, out),
        Value::Array(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write(item, out);
            }
            out.push(']');
        }
        Value::Object(m) => {
            // JavaScript's default sort compares UTF-16 code units; UTF-8 byte order differs
            // for characters beyond the Basic Multilingual Plane.
            let mut entries: Vec<(&String, &Value)> = m.iter().collect();
            entries.sort_by(|a, b| a.0.encode_utf16().cmp(b.0.encode_utf16()));
            out.push('{');
            for (i, (k, item)) in entries.into_iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_string(k, out);
                out.push(':');
                write(item, out);
            }
            out.push('}');
        }
    }
}

fn write_string(s: &str, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{8}' => out.push_str("\\b"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\u{c}' => out.push_str("\\f"),
            '\r' => out.push_str("\\r"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParseError {
    /// Byte offset into the text where reading stopped.
    pub offset: usize,
    pub message: String,
}

/// The deepest array or object nesting the reader accepts.
pub const MAX_DEPTH: usize = 256;

pub fn parse(text: &str) -> Result<Value, ParseError> {
    crate::json_read::parse(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn n(x: f64) -> String {
        number_text(x)
    }

    #[test]
    fn numbers_spell_as_javascript_does() {
        assert_eq!(n(0.0), "0");
        assert_eq!(n(-0.0), "-0");
        assert_eq!(n(1.0), "1");
        assert_eq!(n(-12.5), "-12.5");
        assert_eq!(n(0.1), "0.1");
        assert_eq!(n(100.0), "100");
        assert_eq!(n(123456789012345680000.0), "123456789012345680000");
        assert_eq!(n(1e21), "1e+21");
        assert_eq!(n(1.5e300), "1.5e+300");
        assert_eq!(n(0.000001), "0.000001");
        assert_eq!(n(1e-7), "1e-7");
        assert_eq!(n(1.2345e-7), "1.2345e-7");
        assert_eq!(n(5e-324), "5e-324");
        assert_eq!(n(f64::MAX), "1.7976931348623157e+308");
        assert_eq!(n(9007199254740993.0), "9007199254740992");
        assert_eq!(n(0.30000000000000004), "0.30000000000000004");
        assert_eq!(n(f64::NAN), "NaN");
        assert_eq!(n(f64::INFINITY), "Infinity");
        assert_eq!(n(f64::NEG_INFINITY), "-Infinity");
    }

    #[test]
    fn writer_sorts_keys_at_every_depth() {
        let v = parse(r#"{"b":1,"a":{"z":[{"y":2,"x":1}],"c":null}}"#).unwrap();
        assert_eq!(canonical(&v), r#"{"a":{"c":null,"z":[{"x":1,"y":2}]},"b":1}"#);
    }

    #[test]
    fn keys_sort_by_utf16_code_unit_not_by_byte() {
        // U+FFFF is one unit 0xFFFF; U+10000 is the pair D800 DC00, so it sorts first in JS.
        // Sorted by UTF-8 bytes (or by code point) the order would be the other way round.
        let v = Value::object([
            ("\u{FFFF}", Value::Null),
            ("\u{10000}", Value::Null),
            ("a", Value::Null),
        ]);
        assert_eq!(canonical(&v), "{\"a\":null,\"\u{10000}\":null,\"\u{FFFF}\":null}");
    }

    #[test]
    fn strings_escape_as_json_stringify_does() {
        let v = Value::string("a\"b\\c\n\r\t\u{8}\u{c}\u{1}\u{1f}/\u{7f}é\u{2028}");
        assert_eq!(
            canonical(&v),
            "\"a\\\"b\\\\c\\n\\r\\t\\b\\f\\u0001\\u001f/\u{7f}é\u{2028}\""
        );
    }

    #[test]
    fn non_finite_and_negative_zero_are_spelled_out() {
        let v = Value::Array(vec![
            Value::Number(f64::NAN),
            Value::Number(f64::INFINITY),
            Value::Number(f64::NEG_INFINITY),
            Value::Number(-0.0),
            Value::Number(0.0),
        ]);
        assert_eq!(canonical(&v), "[NaN,Infinity,-Infinity,-0,0]");
    }

    #[test]
    fn canonical_text_reads_back_and_writes_the_same() {
        let text = r#"{"a":[NaN,Infinity,-Infinity,-0,0,1e+21,1e-7,0.1],"b":{"c":"x\ny","d":[]},"e":{},"f":true,"g":false,"h":null}"#;
        let v = parse(text).unwrap();
        assert_eq!(canonical(&v), text);
        let a = v.get("a").and_then(Value::as_array).unwrap();
        assert!(a[0].as_f64().unwrap().is_nan());
        assert_eq!(a[3].as_f64().unwrap().to_bits(), (-0.0f64).to_bits());
    }

    #[test]
    fn reader_keeps_source_order() {
        let v = parse(r#"{"b":1,"a":2,"c":{"b":3}}"#).unwrap();
        let Value::Object(m) = &v else { panic!("not an object") };
        assert_eq!(m.keys().map(String::as_str).collect::<Vec<_>>(), ["b", "a", "c"]);
        assert_eq!(v.get("b").and_then(Value::as_f64), Some(1.0));
    }

    #[test]
    fn reader_refuses_a_duplicate_key_naming_it() {
        let e = parse(r#"{"b":1,"a":2,"b":3}"#).unwrap_err();
        assert!(e.message.contains("duplicate key \"b\""), "{e:?}");
        assert_eq!(e.offset, 13, "the second key's quote");
        assert!(parse(r#"{"x":{"k":1,"k":2}}"#).is_err(), "nested too");
        assert!(parse(r#"[{"k":1},{"k":2}]"#).is_ok(), "siblings may repeat a key");
    }

    #[test]
    fn reader_reads_whitespace_escapes_and_surrogate_pairs() {
        let v = parse(" \t\r\n{ \"k\" : [ 1 , \"\\u00e9\\ud83d\\ude00\\/\\b\\f\" ] } \n").unwrap();
        let s = v.get("k").and_then(Value::as_array).unwrap()[1].as_str().unwrap();
        assert_eq!(s, "é😀/\u{8}\u{c}");
    }

    #[test]
    fn reader_numbers() {
        for (text, want) in [
            ("0", 0.0),
            ("-1", -1.0),
            ("1.5e3", 1500.0),
            ("1E-2", 0.01),
            ("123456789012345680000", 1.2345678901234568e20),
        ] {
            assert_eq!(parse(text).unwrap().as_f64(), Some(want), "{text}");
        }
    }

    #[test]
    fn reader_refuses_with_an_offset() {
        for (text, offset) in [
            ("", 0),
            ("[1,]", 3),
            ("{\"a\":1,}", 7),
            ("{a:1}", 1),
            ("01", 1),
            ("1.", 2),
            ("+1", 0),
            ("-", 1),
            ("\"abc", 4),
            ("\"\\x\"", 1),
            ("\"\\ud800\"", 1),
            ("\"\\udc00\"", 1),
            ("\"a\nb\"", 2),
            ("[1] 2", 4),
            ("tru", 0),
            ("Infinit", 0),
            ("[1 2]", 3),
            ("{\"a\" 1}", 5),
        ] {
            let e = parse(text).expect_err(text);
            assert_eq!(e.offset, offset, "{text:?}: {}", e.message);
            assert!(!e.message.is_empty());
        }
    }

    #[test]
    fn reader_limits_depth() {
        let ok = format!("{}{}", "[".repeat(MAX_DEPTH), "]".repeat(MAX_DEPTH));
        assert!(parse(&ok).is_ok());
        let deep = format!("{}{}", "[".repeat(MAX_DEPTH + 1), "]".repeat(MAX_DEPTH + 1));
        let e = parse(&deep).unwrap_err();
        assert_eq!(e.offset, MAX_DEPTH);
    }

    #[test]
    fn accessors() {
        let v = Value::object([("a", Value::string("x")), ("b", Value::Number(2.0))]);
        assert_eq!(v.get("a").and_then(Value::as_str), Some("x"));
        assert_eq!(v.get("b").and_then(Value::as_f64), Some(2.0));
        assert_eq!(v.get("c"), None);
        assert_eq!(Value::Null.get("a"), None);
        assert_eq!(Value::Null.as_str(), None);
        assert_eq!(v.as_array(), None);
    }
}
