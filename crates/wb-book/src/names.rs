//! What the resolver knows of the workbench: its addressable names as plain data, and the few questions that need the
//! built workbench (a write's result, an edited file's check) as a trait the caller implements. The crate stays free of
//! the checker, so the page and the command line can both feed it.

/// The panes every workbench has: the kit's own, beside its views and panels.
pub const KIT_PANES: &[&str] = &[
    "editor",
    "controls",
    "timeline",
    "diagnostics",
    "run",
    "debugger",
    "ask",
    "book",
];

/// What a Control's `value=` may be.
#[derive(Clone, Debug, PartialEq)]
pub enum ValueTy {
    Number {
        lo: f64,
        hi: f64,
    },
    Int {
        lo: f64,
        hi: f64,
    },
    Bool,
    /// Raw text: `value=` is the text itself, not a quoted string.
    Text,
    /// An enum's members; `value=.<member>`.
    Member(Vec<String>),
    /// A kind whose value this crate does not check.
    Any,
}

/// One Control as a link names it.
#[derive(Clone, Debug, PartialEq)]
pub struct ControlName {
    /// The page's spelling: bare in a single Program, `<part>.<name>` in a workbench file.
    pub name: String,
    /// The kind as `.<kind>(...)` writes it: `number`, `buttons`, `triggers`, ...
    pub kind: String,
    /// A `buttons` Control's button names (its record's field names); `press=` takes one.
    pub buttons: Vec<String>,
    /// A `triggers` Control's count; `index=` is below it.
    pub triggers: usize,
    pub value: ValueTy,
}

/// Every name a link can address, spelled as the page spells it. Each field is the whole list: the resolver only
/// tests membership and offers the nearest as a did-you-mean.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Names {
    /// `open?name=`: the entry's `pub let`s.
    pub programs: Vec<String>,
    /// `open?name=`: the packages' examples, by file stem.
    pub examples: Vec<String>,
    /// `set?param=`: the entry's top-level `let <name> = param(...)`.
    pub params: Vec<String>,
    /// `set?path=` roots: every top-level `let` of the entry, `pub` or not.
    pub roots: Vec<String>,
    pub controls: Vec<ControlName>,
    pub actions: Vec<String>,
    /// `show?pane=`: views, panels and generated panes of this workbench, and the kit's own.
    pub panes: Vec<String>,
    /// `reveal` and `edit`: the workbench's text files, by the path the Editor's picker shows.
    pub files: Vec<String>,
    /// Whether the workbench has a clock (`seek`, `pause`, `resume`).
    pub has_clock: bool,
}

/// A value as a link writes it, in Bench's spelling.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Number(f64),
    Bool(bool),
    /// `.<name>`: an enum case.
    Member(String),
    /// Anything else: the raw text.
    Text(String),
}

/// A number as Bench writes one (`8`, `-0.25`, `1.5e-3`, `0x10`): digits, an optional `.` with digits after it, an
/// optional exponent, an optional leading `-`, hex (`0x`/`0X` followed by hex digits), and no padding, separators
/// or trailing dot; `None` for any other text.
pub fn parse_number(text: &str) -> Option<f64> {
    let t = text.strip_prefix('-').unwrap_or(text);
    let negative = text.len() > t.len();

    // Hex: 0x or 0X followed by one or more hex digits (no sign inside, no fraction, no exponent).
    if t.len() > 2 && (t.as_bytes()[0] == b'0') && (t.as_bytes()[1] == b'x' || t.as_bytes()[1] == b'X') {
        let digits = &t[2..];
        if !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let v = digits.bytes().fold(0.0, |v, b| {
            v * 16.0 + f64::from(char::from(b).to_digit(16).unwrap_or(0))
        });
        return Some(if negative { -v } else { v }).filter(|v| v.is_finite());
    }

    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let (mantissa, exponent) = match t.find(['e', 'E']) {
        Some(i) => (&t[..i], Some(t[i + 1..].trim_start_matches(['+', '-']))),
        None => (t, None),
    };
    // the exponent's sign is at most one character
    if exponent.is_some_and(|e| !digits(e) || t.len() - mantissa.len() - 1 - e.len() > 1) {
        return None;
    }
    let (whole, fraction) = mantissa.split_once('.').map_or((mantissa, None), |(w, f)| (w, Some(f)));
    if !digits(whole) || fraction.is_some_and(|f| !digits(f)) {
        return None;
    }
    text.parse::<f64>().ok().filter(|v| v.is_finite())
}

impl Value {
    /// Reads a link's value: `true`, `false`, `.case`, a number, else the raw text.
    pub fn parse(text: &str) -> Value {
        if let Some(n) = parse_number(text) {
            return Value::Number(n);
        }
        match text {
            "true" => Value::Bool(true),
            "false" => Value::Bool(false),
            _ => match text.strip_prefix('.') {
                Some(m) if !m.is_empty() && m.chars().all(|c| c.is_alphanumeric() || c == '_') => {
                    Value::Member(m.to_owned())
                }
                _ => Value::Text(text.to_owned()),
            },
        }
    }
}

/// What a refused probe is about; the resolver turns each into its finding.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProbeKind {
    /// No such place or name.
    Name,
    /// A value of another type, or outside its range.
    Value,
    /// The edited text does not check.
    Check,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProbeError {
    pub kind: ProbeKind,
    pub message: String,
}

impl ProbeError {
    pub fn new(kind: ProbeKind, message: impl Into<String>) -> ProbeError {
        ProbeError {
            kind,
            message: message.into(),
        }
    }
}

/// The questions that need the built workbench. The command line answers them from its checked program; nothing here
/// writes anything: each is "would this work".
pub trait Probe {
    /// A workbench file's current text.
    fn file_text(&self, path: &str) -> Option<String>;
    /// How many times `file` declares `name` (a `let`, `fn`, `ui`, `language`, a `control` or `action`, a type).
    fn declaration_count(&self, file: &str, name: &str) -> usize;
    /// Whether writing `value` into the param `let` `name` would work (as a slider release writes it), and the
    /// edited workbench would check.
    fn set_param(&self, name: &str, value: &Value) -> Result<(), ProbeError>;
    /// The same for a builder literal at `address` (`<root>.<key path>`).
    fn set_path(&self, address: &str, value: &Value) -> Result<(), ProbeError>;
    /// Whether the workbench with `file`'s text replaced by `text` still checks; `Err` holds the first finding.
    fn check_edit(&self, file: &str, text: &str) -> Result<(), String>;
    /// Whether `text` checks as a file by itself (a `bench` fence).
    fn check_source(&self, text: &str) -> Result<(), String>;
}
