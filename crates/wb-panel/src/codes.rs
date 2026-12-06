//! A panel's structural mistakes (G). Faults of a layout at one size are problems, not diagnostics.

use wb_base::{Code, Severity};

const fn error(code: &'static str, title: &'static str) -> Code {
    Code {
        code,
        severity: Severity::Error,
        title,
    }
}

/// Every code this crate gives; the README's Codes table is this list.
pub const CODES: &[Code] = &[
    error(
        "G001",
        "A node got the wrong arguments: props that are not an object, a text or button with no string, a grid with no columns, tabs whose labels do not match its children, a meter or slider without min, max or value",
    ),
    error("G002", "A prop the node does not take"),
    error(
        "G003",
        "A prop's value is wrong, or numbers disagree: max at or under min, value outside them, maxLines above 1 without wrap",
    ),
    error("G004", "A color literal: a color is one of the theme's names"),
    error("G005", "scroll on a box whose height is fit, which never scrolls"),
    error("G006", "A send that is missing or is not one of the shapes"),
    error(
        "G007",
        "A child that is not a node or null, a gridRow outside a grid, a grid row of the wrong length, or a header row after a row that is not one",
    ),
    error("G008", "Two children of one box have the same key"),
    error(
        "G009",
        "Boxes more than 200 one inside another: the child that would pass that is left out, with all it holds",
    ),
];
