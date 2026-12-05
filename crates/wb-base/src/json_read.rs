//! The JSON reader behind `json::parse`.

use crate::json::{MAX_DEPTH, ParseError, Value};
use crate::omap::OrderedMap;

pub(crate) fn parse(text: &str) -> Result<Value, ParseError> {
    let mut p = Reader {
        text,
        b: text.as_bytes(),
        i: 0,
    };
    p.ws();
    let v = p.value(0)?;
    p.ws();
    if p.i != p.b.len() {
        return p.fail(p.i, "unexpected characters after the value");
    }
    Ok(v)
}

struct Reader<'a> {
    text: &'a str,
    b: &'a [u8],
    i: usize,
}

type Res<T> = Result<T, ParseError>;

impl Reader<'_> {
    fn fail<T>(&self, offset: usize, message: &str) -> Res<T> {
        Err(ParseError {
            offset,
            message: message.into(),
        })
    }

    fn ws(&mut self) {
        while matches!(self.b.get(self.i), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.i += 1;
        }
    }

    fn eat(&mut self, c: u8) -> bool {
        let hit = self.b.get(self.i) == Some(&c);
        if hit {
            self.i += 1;
        }
        hit
    }

    fn value(&mut self, depth: usize) -> Res<Value> {
        match self.b.get(self.i) {
            None => self.fail(self.i, "unexpected end of input"),
            Some(b'{') => self.object(depth),
            Some(b'[') => self.array(depth),
            Some(b'"') => Ok(Value::String(self.string()?)),
            Some(b't') => self.literal("true", Value::Bool(true)),
            Some(b'f') => self.literal("false", Value::Bool(false)),
            Some(b'n') => self.literal("null", Value::Null),
            Some(b'N') => self.literal("NaN", Value::Number(f64::NAN)),
            Some(b'I') => self.literal("Infinity", Value::Number(f64::INFINITY)),
            Some(b'-') if self.b[self.i + 1..].starts_with(b"Infinity") => {
                self.literal("-Infinity", Value::Number(f64::NEG_INFINITY))
            }
            Some(b'-' | b'0'..=b'9') => self.number(),
            Some(_) => self.fail(self.i, "unexpected character"),
        }
    }

    fn literal(&mut self, word: &str, v: Value) -> Res<Value> {
        if self.b[self.i..].starts_with(word.as_bytes()) {
            self.i += word.len();
            Ok(v)
        } else {
            self.fail(self.i, "unknown literal")
        }
    }

    fn digits(&mut self) -> Res<()> {
        let start = self.i;
        while matches!(self.b.get(self.i), Some(b'0'..=b'9')) {
            self.i += 1;
        }
        if self.i == start {
            return self.fail(self.i, "expected a digit");
        }
        Ok(())
    }

    fn number(&mut self) -> Res<Value> {
        let start = self.i;
        self.eat(b'-');
        // A leading zero stands alone: `01` reads `0`, then fails on the trailing `1`.
        if !self.eat(b'0') {
            self.digits()?;
        }
        if self.eat(b'.') {
            self.digits()?;
        }
        if matches!(self.b.get(self.i), Some(b'e' | b'E')) {
            self.i += 1;
            if !self.eat(b'+') {
                self.eat(b'-');
            }
            self.digits()?;
        }
        match self.text[start..self.i].parse::<f64>() {
            Ok(n) => Ok(Value::Number(n)),
            Err(_) => self.fail(start, "malformed number"),
        }
    }

    fn string(&mut self) -> Res<String> {
        self.i += 1; // the opening quote
        let mut out = String::new();
        let mut run = self.i;
        loop {
            let Some(&c) = self.b.get(self.i) else {
                return self.fail(self.i, "unterminated string");
            };
            match c {
                b'"' => {
                    out.push_str(&self.text[run..self.i]);
                    self.i += 1;
                    return Ok(out);
                }
                0..=0x1f => return self.fail(self.i, "control character in string"),
                b'\\' => {
                    out.push_str(&self.text[run..self.i]);
                    let at = self.i;
                    out.push(self.escape(at)?);
                    run = self.i;
                }
                _ => self.i += 1,
            }
        }
    }

    /// Reads the escape that starts at the backslash `at`; leaves `i` after it.
    fn escape(&mut self, at: usize) -> Res<char> {
        let Some(&e) = self.b.get(at + 1) else {
            return self.fail(at, "unterminated escape");
        };
        self.i = at + 2;
        Ok(match e {
            b'"' => '"',
            b'\\' => '\\',
            b'/' => '/',
            b'b' => '\u{8}',
            b'f' => '\u{c}',
            b'n' => '\n',
            b'r' => '\r',
            b't' => '\t',
            b'u' => {
                let hi = self.hex4(at)?;
                match hi {
                    0xD800..=0xDBFF => {
                        if self.b[self.i..].starts_with(b"\\u") {
                            self.i += 2;
                            let lo = self.hex4(at)?;
                            if (0xDC00..=0xDFFF).contains(&lo) {
                                let cp = 0x10000 + ((hi - 0xD800) << 10) + (lo - 0xDC00);
                                return Ok(char::from_u32(cp).expect("a valid pair"));
                            }
                        }
                        return self.fail(at, "lone surrogate escape");
                    }
                    0xDC00..=0xDFFF => return self.fail(at, "lone surrogate escape"),
                    _ => char::from_u32(hi).expect("not a surrogate"),
                }
            }
            _ => return self.fail(at, "unknown escape"),
        })
    }

    fn hex4(&mut self, at: usize) -> Res<u32> {
        let Some(digits) = self.b.get(self.i..self.i + 4) else {
            return self.fail(at, "short \\u escape");
        };
        let mut n = 0;
        for &d in digits {
            let Some(v) = (d as char).to_digit(16) else {
                return self.fail(at, "bad \\u escape");
            };
            n = n * 16 + v;
        }
        self.i += 4;
        Ok(n)
    }

    fn array(&mut self, depth: usize) -> Res<Value> {
        if depth >= MAX_DEPTH {
            return self.fail(self.i, "nesting too deep");
        }
        self.i += 1;
        let mut items = Vec::new();
        self.ws();
        if self.eat(b']') {
            return Ok(Value::Array(items));
        }
        loop {
            self.ws();
            items.push(self.value(depth + 1)?);
            self.ws();
            if self.eat(b',') {
                continue;
            }
            if self.eat(b']') {
                return Ok(Value::Array(items));
            }
            return self.fail(self.i, "expected ',' or ']'");
        }
    }

    fn object(&mut self, depth: usize) -> Res<Value> {
        if depth >= MAX_DEPTH {
            return self.fail(self.i, "nesting too deep");
        }
        self.i += 1;
        let mut m = OrderedMap::new();
        self.ws();
        if self.eat(b'}') {
            return Ok(Value::Object(m));
        }
        loop {
            self.ws();
            if self.b.get(self.i) != Some(&b'"') {
                return self.fail(self.i, "expected a string key");
            }
            let key_at = self.i;
            let k = self.string()?;
            if m.get(&k).is_some() {
                return self.fail(key_at, &format!("duplicate key {k:?}"));
            }
            self.ws();
            if !self.eat(b':') {
                return self.fail(self.i, "expected ':'");
            }
            self.ws();
            let v = self.value(depth + 1)?;
            m.insert(k, v);
            self.ws();
            if self.eat(b',') {
                continue;
            }
            if self.eat(b'}') {
                return Ok(Value::Object(m));
            }
            return self.fail(self.i, "expected ',' or '}'");
        }
    }
}
