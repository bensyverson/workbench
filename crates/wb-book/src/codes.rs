//! The book's finding codes (the `M` family) and the finding they come in. BOOK.md's table is this list.

use wb_base::{Code, Severity};

const fn error(code: &'static str, title: &'static str) -> Code {
    Code {
        code,
        severity: Severity::Error,
        title,
    }
}

const fn warning(code: &'static str, title: &'static str) -> Code {
    Code {
        code,
        severity: Severity::Warning,
        title,
    }
}

pub const M001: &str = "M001";
pub const M002: &str = "M002";
pub const M003: &str = "M003";
pub const M004: &str = "M004";
pub const M005: &str = "M005";
pub const M006: &str = "M006";
pub const M007: &str = "M007";
pub const M008: &str = "M008";
pub const M009: &str = "M009";
pub const M010: &str = "M010";
pub const M011: &str = "M011";
pub const M012: &str = "M012";
pub const M013: &str = "M013";
pub const M014: &str = "M014";
pub const M015: &str = "M015";
pub const M016: &str = "M016";
pub const M017: &str = "M017";
pub const M018: &str = "M018";

/// Every code this crate gives.
pub const CODES: &[Code] = &[
    error(
        M001,
        "A link that is not a well-formed wb: link: an unknown verb or argument, a missing or repeated one, or a bad percent-encoding",
    ),
    error(
        M002,
        "A link naming something the workbench does not have: a Program, example, param, path root, Control, button, action, pane, file or declaration",
    ),
    error(
        M003,
        "A link value of the wrong type or outside its range, a Control form its kind does not take, or a #<id> naming no fence",
    ),
    error(
        M004,
        "seek, pause or resume in a workbench with no clock, or a seek time that is not a number of 0 or more",
    ),
    error(
        M005,
        "A find text that occurs no time or more than once, or a name that is declared more than once",
    ),
    error(M006, "A link whose edit leaves the workbench not checking"),
    error(
        M007,
        "A play link whose log is not a book/<story>.json of the book, or is not JSON",
    ),
    error(M008, "A bench fence that does not check as a whole file"),
    error(
        M009,
        "A quoted fence (bench file=<path>) whose lines are not in that file, in order",
    ),
    error(M010, "A book link to a page or a heading the book does not have"),
    warning(M011, "The workbench has no book/quick-start.md"),
    warning(
        M012,
        "A Quick Start with fewer than three live links, or over its length",
    ),
    warning(M013, "A chapter with no live link"),
    warning(M014, "A page whose title is not followed by a summary paragraph"),
    warning(M015, "A link that is neither wb: nor https:, shown as text"),
    error(M016, "Two fences of one page with the same id"),
    warning(M017, "The book was not checked because the workbench does not build"),
    warning(M018, "A book page that is not UTF-8 text, left out of the book"),
];
