//! The one error of this crate: a code, what is wrong, and what to write instead.

use crate::verb::Verb;
use wb_base::{Code, Severity};

pub const U001: &str = "U001";
pub const U002: &str = "U002";
pub const U003: &str = "U003";
pub const U004: &str = "U004";
pub const U005: &str = "U005";
pub const U006: &str = "U006";
pub const U007: &str = "U007";
pub const U008: &str = "U008";
pub const U009: &str = "U009";
pub const U010: &str = "U010";
pub const U011: &str = "U011";
pub const U012: &str = "U012";
pub const U013: &str = "U013";

const fn error(code: &'static str, title: &'static str) -> Code {
    Code {
        code,
        severity: Severity::Error,
        title,
    }
}

/// Every code this crate gives.
pub const CODES: &[Code] = &[
    error(U001, "unknown verb"),
    error(U002, "unknown argument for the verb"),
    error(U003, "an argument given twice"),
    error(U004, "an argument that is not name=value"),
    error(U005, "a required argument is missing"),
    error(U006, "none of a one-of group is given"),
    error(U007, "more than one of a one-of group is given"),
    error(U008, "the arguments do not fit together (a verb's own rule)"),
    error(U009, "malformed percent-encoding"),
    error(U010, "a quoted value is malformed"),
    error(U011, "a bad @T prefix"),
    error(U012, "the verb is not carried by this surface"),
    error(U013, "a fence reference where there is no page"),
];

/// A refused command: `message` says what is wrong, `tip` says what to write instead.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerbError {
    pub code: &'static str,
    pub message: String,
    pub tip: String,
    /// The verb whose argument rules refused the command, when they did: a line that did not parse at all has none.
    pub refused_by: Option<Verb>,
}

impl VerbError {
    pub(crate) fn new(code: &'static str, message: impl Into<String>, tip: impl Into<String>) -> VerbError {
        VerbError {
            code,
            message: message.into(),
            tip: tip.into(),
            refused_by: None,
        }
    }

    pub(crate) fn of_verb(mut self, verb: Verb) -> VerbError {
        self.refused_by = Some(verb);
        self
    }

    /// Whether an `expect` was refused for its arguments (an unknown subject, a bad comparator value, comparators that
    /// conflict). A script treats that as an assertion that failed, not as a line that does not parse.
    pub fn is_assertion_refusal(&self) -> bool {
        self.refused_by == Some(Verb::Expect)
    }

    /// `<code> <message> (<tip>)`, the one line a console prints.
    pub fn line(&self) -> String {
        format!("{} {} ({})", self.code, self.message, self.tip)
    }
}

impl std::fmt::Display for VerbError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for VerbError {}

/// The edit distance of two words, for a did-you-mean.
fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut prev = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let cur = row[j + 1];
            row[j + 1] = (prev + usize::from(ca != *cb)).min(row[j] + 1).min(row[j + 1] + 1);
            prev = cur;
        }
    }
    row[b.len()]
}

/// The candidate nearest to `word`, when one is near enough to be a typo of it.
pub(crate) fn nearest<'a>(word: &str, candidates: impl IntoIterator<Item = &'a str>) -> Option<&'a str> {
    let word = word.to_lowercase();
    candidates
        .into_iter()
        .map(|c| (distance(&word, &c.to_lowercase()), c))
        .min()
        .filter(|(d, c)| *d <= 2.max(c.chars().count() / 3))
        .map(|(_, c)| c)
}
