//! The value a write puts in the text: one type for the player that decides a write and the
//! write-back that makes the text edit, so the two sides of that seam cannot drift.

/// A value to write: the target's type says which. An `f64` place takes a float and an `int` place a
/// whole number (write-back trusts the variant it is given); the rest are each the one type's place.
#[derive(Clone, Debug, PartialEq)]
pub enum Literal {
    F64(f64),
    Int(i64),
    Bool(bool),
    /// A `String`, or a name of a kind (a `pick`): written as a text literal.
    Str(String),
    /// A member of an enum, by name: written `.<name>`.
    Member(String),
    /// A `vec2` or `vec3`: its components.
    Vec(Vec<f64>),
    /// A `[vec2 max <n>]`.
    Points(Vec<[f64; 2]>),
    /// An optional place's `none`: the Program picks (VIEWS.md `[control.auto]`). Written `none`.
    None,
}
