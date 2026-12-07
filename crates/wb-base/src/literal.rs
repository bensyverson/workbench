//! The number a value is written as: one type for the player that decides a write and the
//! write-back that makes the text edit, so the two sides of that seam cannot drift.

/// A value to write: the target's type says which. An `f64` place takes a float and an `int` place a
/// whole number (write-back trusts the variant it is given).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Literal {
    F64(f64),
    Int(i64),
}
