//! The diagnostic shape every checker reports in, and the registry of its codes.

use crate::json::Value;
use crate::omap::OrderedMap;
use crate::span::{Loc, OffsetMap, Position, Span};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Severity {
    Error,
    Warning,
    /// Information: a finding that is no defect (a layout the author may expect), never a failing exit.
    Note,
}

impl Severity {
    /// `"error"`, `"warning"` or `"note"`, as the JS kit spells it.
    pub fn as_str(self) -> &'static str {
        match self {
            Severity::Error => "error",
            Severity::Warning => "warning",
            Severity::Note => "note",
        }
    }
}

/// A machine-applicable replacement of `range` in the source text.
///
/// A set of edits is applied by position, and edits with the same range are applied in the
/// order given: at one offset, the earlier edit's text comes first. The edits of a set must not
/// overlap.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edit {
    pub range: Span,
    pub text: String,
}

/// How far a diagnostic's edits can be trusted to be applied without asking the author.
///
/// Ordered from most to least trusted, so a caller that applies "up to `Suggested`" compares
/// with `<=`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Applicability {
    /// The edits keep what the program means (`xs.count()` to `xs.count`).
    #[default]
    Safe,
    /// The edits are the likely intent, and the author should confirm them.
    Suggested,
}

impl Applicability {
    /// `"safe"` or `"suggested"`, as `--json` spells it.
    pub fn as_str(self) -> &'static str {
        match self {
            Applicability::Safe => "safe",
            Applicability::Suggested => "suggested",
        }
    }
}

/// One registered code: a crate declares its codes as a `const` slice of these.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Code {
    pub code: &'static str,
    pub severity: Severity,
    /// What the code means, in a line, for the README table and `wb explain`.
    pub title: &'static str,
}

/// What is wrong, where, and what to write instead. `range` is in UTF-8 bytes of the text
/// the diagnostic is about; [`Diagnostic::to_json`] maps it to UTF-16 and adds `loc`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    pub code: String,
    pub severity: Severity,
    pub message: String,
    pub tip: String,
    pub range: Span,
    /// Empty when the rewrite is not mechanical.
    pub edits: Vec<Edit>,
    /// How far `edits` can be trusted; `Safe` (and meaningless) when there are none.
    pub applicability: Applicability,
}

impl Diagnostic {
    /// The kit's JSON shape: `code, severity, message, tip, loc, range` and, when there are
    /// edits, `edits`. Ranges are UTF-16 offsets, `loc` is line from 1 and column from 0.
    /// `None` when a range does not fit `map`'s text.
    pub fn to_json(&self, map: &OffsetMap) -> Option<Value> {
        let loc = map.loc(self.range)?;
        let [start, end] = map.range16(self.range)?;
        let mut fields = vec![
            ("code", Value::string(self.code.as_str())),
            ("severity", Value::string(self.severity.as_str())),
            ("message", Value::string(self.message.as_str())),
            ("tip", Value::string(self.tip.as_str())),
            ("loc", loc_json(loc)),
            ("range", range_json(start, end)),
        ];
        if !self.edits.is_empty() {
            let mut edits = Vec::new();
            for e in &self.edits {
                let [s, t] = map.range16(e.range)?;
                edits.push(Value::object([
                    ("range", range_json(s, t)),
                    ("text", Value::string(e.text.as_str())),
                ]));
            }
            fields.push(("edits", Value::Array(edits)));
        }
        Some(Value::object(fields))
    }

    /// [`Diagnostic::to_json`] plus, when there are edits, `applicability` (`"safe"` or
    /// `"suggested"`) after them. `to_json` stays the JS kit's exact shape, which the parser's
    /// parity goldens compare byte for byte; the command line and the page use this one.
    pub fn to_json_with_applicability(&self, map: &OffsetMap) -> Option<Value> {
        let mut v = self.to_json(map)?;
        if let Value::Object(o) = &mut v
            && !self.edits.is_empty()
        {
            o.insert("applicability".to_string(), Value::string(self.applicability.as_str()));
        }
        Some(v)
    }
}

fn range_json(start: usize, end: usize) -> Value {
    Value::Array(vec![Value::Number(start as f64), Value::Number(end as f64)])
}

fn loc_json(loc: Loc) -> Value {
    let pos = |p: Position| {
        Value::object([
            ("line", Value::Number(p.line as f64)),
            ("column", Value::Number(p.column as f64)),
        ])
    };
    Value::object([("start", pos(loc.start)), ("end", pos(loc.end))])
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RegistryError {
    /// A code is one or more capital letters then three or more digits: `E001`, `P012`.
    BadFormat(String),
    Duplicate(String),
    Unknown(String),
}

/// Every code a build knows, in registration order.
#[derive(Default)]
pub struct Registry {
    codes: OrderedMap<String, Code>,
}

impl Registry {
    pub fn new() -> Registry {
        Registry::default()
    }
    pub fn add(&mut self, code: Code) -> Result<(), RegistryError> {
        if !well_formed(code.code) {
            return Err(RegistryError::BadFormat(code.code.into()));
        }
        if self.codes.contains_key(code.code) {
            return Err(RegistryError::Duplicate(code.code.into()));
        }
        self.codes.insert(code.code.into(), code);
        Ok(())
    }
    pub fn add_all(&mut self, codes: &[Code]) -> Result<(), RegistryError> {
        codes.iter().try_for_each(|c| self.add(*c))
    }
    pub fn get(&self, code: &str) -> Option<&Code> {
        self.codes.get(code)
    }
    pub fn iter(&self) -> impl Iterator<Item = &Code> {
        self.codes.values()
    }
    /// A diagnostic for a registered code, with the severity the registry holds.
    pub fn diagnostic(
        &self,
        code: &str,
        message: impl Into<String>,
        tip: impl Into<String>,
        range: Span,
    ) -> Result<Diagnostic, RegistryError> {
        let c = self.get(code).ok_or_else(|| RegistryError::Unknown(code.into()))?;
        Ok(Diagnostic {
            code: c.code.into(),
            severity: c.severity,
            message: message.into(),
            tip: tip.into(),
            range,
            edits: Vec::new(),
            applicability: Applicability::Safe,
        })
    }
}

fn well_formed(code: &str) -> bool {
    let letters = code.bytes().take_while(u8::is_ascii_uppercase).count();
    let digits = &code[letters..];
    letters > 0 && digits.len() >= 3 && digits.bytes().all(|b| b.is_ascii_digit())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::json::canonical;

    const CODES: &[Code] = &[
        Code {
            code: "E001",
            severity: Severity::Error,
            title: "unexpected token",
        },
        Code {
            code: "W002",
            severity: Severity::Warning,
            title: "loose comparison",
        },
    ];

    #[test]
    fn severity_spelling() {
        assert_eq!(Severity::Error.as_str(), "error");
        assert_eq!(Severity::Warning.as_str(), "warning");
    }

    #[test]
    fn registry_keeps_order_and_looks_up() {
        let mut r = Registry::new();
        r.add_all(CODES).unwrap();
        assert_eq!(r.iter().map(|c| c.code).collect::<Vec<_>>(), ["E001", "W002"]);
        assert_eq!(r.get("W002").map(|c| c.severity), Some(Severity::Warning));
        assert_eq!(r.get("E999"), None);
    }

    #[test]
    fn registry_refuses_duplicates_and_bad_formats() {
        let mut r = Registry::new();
        r.add(CODES[0]).unwrap();
        assert_eq!(r.add(CODES[0]), Err(RegistryError::Duplicate("E001".into())));
        for bad in ["", "E1", "e001", "001", "E00A", "E 001", "EE"] {
            let c = Code {
                code: bad,
                severity: Severity::Error,
                title: "",
            };
            assert_eq!(r.add(c), Err(RegistryError::BadFormat(bad.into())), "{bad:?}");
        }
        for ok in ["P001", "AB0123", "S110"] {
            assert!(
                r.add(Code {
                    code: ok,
                    severity: Severity::Error,
                    title: ""
                })
                .is_ok(),
                "{ok}"
            );
        }
        assert_eq!(r.iter().count(), 4);
    }

    #[test]
    fn add_all_stops_at_the_first_refusal() {
        let mut r = Registry::new();
        let codes = [CODES[0], CODES[0], CODES[1]];
        assert_eq!(r.add_all(&codes), Err(RegistryError::Duplicate("E001".into())));
        assert_eq!(r.iter().count(), 1);
    }

    #[test]
    fn diagnostic_takes_the_registered_severity() {
        let mut r = Registry::new();
        r.add_all(CODES).unwrap();
        let d = r.diagnostic("W002", "loose ==", "write ===", Span::new(1, 3)).unwrap();
        assert_eq!(d.code, "W002");
        assert_eq!(d.severity, Severity::Warning);
        assert_eq!(d.range, Span::new(1, 3));
        assert!(d.edits.is_empty());
        assert_eq!(
            r.diagnostic("X999", "", "", Span::default()),
            Err(RegistryError::Unknown("X999".into()))
        );
    }

    #[test]
    fn json_shape_matches_the_js_kit() {
        let d = Diagnostic {
            code: "S110".into(),
            severity: Severity::Error,
            message: "var".into(),
            tip: "use let".into(),
            range: Span::new(3, 6),
            edits: vec![],
            applicability: Applicability::Safe,
        };
        // "é" is two bytes, one unit: byte 3 is unit 2 on line 1; byte 6 is on line 2.
        let map = OffsetMap::new("aé\nvar x");
        let v = d.to_json(&map).unwrap();
        assert_eq!(
            canonical(&v),
            r#"{"code":"S110","loc":{"end":{"column":2,"line":2},"start":{"column":2,"line":1}},"message":"var","range":[2,5],"severity":"error","tip":"use let"}"#
        );
        // Insertion order is the JS kit's field order.
        let Value::Object(o) = &v else { panic!() };
        assert_eq!(
            o.keys().map(String::as_str).collect::<Vec<_>>(),
            ["code", "severity", "message", "tip", "loc", "range"]
        );
    }

    #[test]
    fn json_edits_are_present_only_when_there_are_some() {
        let d = Diagnostic {
            code: "S110".into(),
            severity: Severity::Warning,
            message: "m".into(),
            tip: "t".into(),
            range: Span::new(0, 3),
            edits: vec![Edit {
                range: Span::new(0, 3),
                text: "let".into(),
            }],
            applicability: Applicability::Safe,
        };
        let v = d.to_json(&OffsetMap::new("var x")).unwrap();
        let edits = v.get("edits").and_then(Value::as_array).unwrap();
        assert_eq!(edits.len(), 1);
        assert_eq!(canonical(&edits[0]), r#"{"range":[0,3],"text":"let"}"#);
        assert_eq!(v.get("severity").and_then(Value::as_str), Some("warning"));
    }

    #[test]
    fn applicability_spells_and_orders() {
        assert_eq!(Applicability::Safe.as_str(), "safe");
        assert_eq!(Applicability::Suggested.as_str(), "suggested");
        assert!(Applicability::Safe < Applicability::Suggested);
        assert_eq!(Applicability::default(), Applicability::Safe);
    }

    #[test]
    fn json_edits_carry_their_applicability() {
        let mut d = Diagnostic {
            code: "S110".into(),
            severity: Severity::Error,
            message: "m".into(),
            tip: "t".into(),
            range: Span::new(0, 3),
            edits: vec![Edit {
                range: Span::new(0, 3),
                text: "let".into(),
            }],
            applicability: Applicability::Suggested,
        };
        let map = OffsetMap::new("var x");
        let v = d.to_json_with_applicability(&map).unwrap();
        assert_eq!(v.get("applicability").and_then(Value::as_str), Some("suggested"));
        assert!(
            d.to_json(&map).unwrap().get("applicability").is_none(),
            "to_json is the JS kit's shape, which has no such field"
        );
        d.edits.clear();
        let v = d.to_json_with_applicability(&map).unwrap();
        assert!(v.get("applicability").is_none(), "no edits, nothing to apply");
    }

    #[test]
    fn json_is_none_when_a_range_does_not_fit_the_text() {
        let d = Diagnostic {
            code: "E001".into(),
            severity: Severity::Error,
            message: String::new(),
            tip: String::new(),
            range: Span::new(0, 99),
            edits: vec![],
            applicability: Applicability::Safe,
        };
        assert_eq!(d.to_json(&OffsetMap::new("abc")), None);
    }
}
