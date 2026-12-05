//! The syntax phase's diagnostic codes, E001 to E021, as the retired JS parser's `codes.js` named them.

use wb_base::{Code, Diagnostic, Edit, Registry, Severity, Span};

pub const UNEXPECTED: &str = "E001";
pub const UNTERMINATED: &str = "E002";
pub const BAD_CHAR: &str = "E003";
pub const BAD_NUMBER: &str = "E004";
pub const EDITION: &str = "E005";
pub const STAGE2: &str = "E006";
pub const REFUSED_WORD: &str = "E007";
pub const LEADING_OPERATOR: &str = "E008";
pub const NON_ASSOCIATIVE: &str = "E009";
pub const COALESCE_ARITHMETIC: &str = "E010";
pub const NEGATED_POWER: &str = "E011";
pub const BAD_FORMAT: &str = "E012";
pub const SEMICOLON: &str = "E013";
pub const BARE_RANGE: &str = "E014";
pub const BAD_PATTERN: &str = "E015";
pub const USE_FIRST: &str = "E016";
pub const BLOCK_COMMENT: &str = "E017";
pub const ELSE_NEWLINE: &str = "E018";
pub const RANGE_OUTSIDE_FOR: &str = "E019";
pub const TOP_LEVEL_VAR: &str = "E020";
pub const TOO_DEEP: &str = "E021";

const fn error(code: &'static str, title: &'static str) -> Code {
    Code {
        code,
        severity: Severity::Error,
        title,
    }
}

/// Every code this crate reports, in code order.
pub const CODES: &[Code] = &[
    error(UNEXPECTED, "Unexpected token; the message says what was expected"),
    error(UNTERMINATED, "Unterminated string, Char literal or `{` interpolation"),
    error(BAD_CHAR, "Unexpected character, bad escape, or a lone `}` in a string"),
    error(BAD_NUMBER, "Malformed number (underscore, suffix, `0x` with no digits)"),
    error(
        EDITION,
        "The edition line `bench 1` is missing, not first, or not edition 1",
    ),
    error(
        STAGE2,
        "Module syntax (stage 2): `name`, `builder`, `language`, `file`, `...`, a field range",
    ),
    error(
        REFUSED_WORD,
        "A refused word: `throw`, `catch`, `do`, `guard`, `if let`",
    ),
    error(LEADING_OPERATOR, "A line starts with a binary operator"),
    error(NON_ASSOCIATIVE, "Comparisons or `is` chained without parentheses"),
    error(COALESCE_ARITHMETIC, "`??` next to unparenthesized arithmetic"),
    error(NEGATED_POWER, "A unary minus directly on a `**` base"),
    error(
        BAD_FORMAT,
        "A bad interpolation format (`:.<n>`, `:,` and `:,.<n>` are the formats)",
    ),
    error(SEMICOLON, "A semicolon"),
    error(BARE_RANGE, "`..` without `<`"),
    error(
        BAD_PATTERN,
        "A pattern the language has no form for: nested, guarded, tuple, range, bare name",
    ),
    error(USE_FIRST, "A `use` after another declaration"),
    error(BLOCK_COMMENT, "A block comment"),
    error(ELSE_NEWLINE, "`else` on a new line"),
    error(RANGE_OUTSIDE_FOR, "`..<` outside a `for`"),
    error(TOP_LEVEL_VAR, "A top-level `var`"),
    error(TOO_DEEP, "Too big to check"),
];

/// A registry holding [`CODES`].
pub fn registry() -> Registry {
    let mut r = Registry::new();
    r.add_all(CODES).expect("the syntax codes are well formed and distinct");
    r
}

/// A diagnostic for one of this crate's codes; every one is an error.
pub(crate) fn diagnostic(
    code: &'static str,
    message: String,
    tip: &str,
    start: usize,
    end: usize,
    edits: Vec<Edit>,
) -> Diagnostic {
    Diagnostic {
        code: code.to_string(),
        severity: Severity::Error,
        message,
        tip: tip.to_string(),
        range: Span::new(start, end.max(start)),
        edits,
        // Both of the parser's edits (a stray `;`, a missing edition line) keep the meaning.
        applicability: wb_base::Applicability::Safe,
    }
}
