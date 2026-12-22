//! JSON as a program outside writes it. `JSON.stringify` writes a text cut inside a surrogate pair with half of the
//! pair escaped, which is JSON (RFC 8259) and no text: each unpaired half is read as U+FFFD.

use wb_base::{Value, parse};

/// The half of a surrogate pair that the `\uXXXX` at `at` escapes: `Some(true)` for the leading one.
fn half(bytes: &[u8], at: usize) -> Option<bool> {
    let [b'\\', b'u', hex @ ..] = bytes.get(at..at + 6)? else {
        return None;
    };
    let unit = u16::from_str_radix(std::str::from_utf8(hex).ok()?, 16).ok()?;
    match unit {
        0xD800..=0xDBFF => Some(true),
        0xDC00..=0xDFFF => Some(false),
        _ => None,
    }
}

/// [`wb_base::parse`], with each escape of an unpaired surrogate read as `\ufffd`.
pub(crate) fn parse_outside(text: &str) -> Option<Value> {
    let mut bytes = text.as_bytes().to_vec();
    let mut at = 0;
    while let Some(found) = bytes.get(at..).and_then(|rest| rest.iter().position(|&b| b == b'\\')) {
        at += found;
        at += match half(&bytes, at) {
            Some(true) if half(&bytes, at + 6) == Some(false) => 12,
            Some(_) => {
                bytes[at..at + 6].copy_from_slice(b"\\ufffd");
                6
            }
            // the escaped character is passed with its backslash, so that `\\ud800` is no escape
            None => 2,
        };
    }
    parse(std::str::from_utf8(&bytes).ok()?).ok()
}
