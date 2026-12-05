//! The checker's diagnostic codes, letter `A` (the parser's are `E`; `J` is reserved).

use wb_base::{Code, Registry, Severity};

pub const UNKNOWN_NAME: &str = "A001";
pub const UNKNOWN_TYPE: &str = "A002";
pub const DUPLICATE_DECL: &str = "A003";
pub const CLASH: &str = "A004";
pub const USE_UNRESOLVED: &str = "A005";
pub const USE_CYCLE: &str = "A006";
pub const MISMATCH: &str = "A007";
pub const NUM_MIX: &str = "A008";
pub const LITERAL_RANGE: &str = "A009";
pub const NO_FUNCTION: &str = "A010";
pub const ARITY: &str = "A011";
pub const LABEL: &str = "A012";
pub const INOUT_MARK: &str = "A013";
pub const FAIL_CONTEXT: &str = "A014";
pub const NONE_COMPARE: &str = "A015";
pub const NESTED_OPTIONAL: &str = "A016";
pub const STRING_LENGTH: &str = "A017";
pub const PROPERTY_CALLED: &str = "A018";
pub const INTERP_TYPE: &str = "A019";
pub const MAP_COMPOUND: &str = "A020";
pub const NOT_BOOL: &str = "A021";
pub const NOT_EXHAUSTIVE: &str = "A022";
pub const MATCH_ARMS: &str = "A023";
pub const CANNOT_INFER: &str = "A024";
pub const OPAQUE: &str = "A025";
pub const NOT_ASSIGNABLE: &str = "A026";
pub const FOR_SOURCE: &str = "A027";
pub const CAPACITY: &str = "A028";
pub const NEG_EXPONENT: &str = "A029";
pub const TYPE_CYCLE: &str = "A030";
pub const CONST_RULE: &str = "A031";
pub const FN_VALUE: &str = "A032";
pub const NO_MEMBER: &str = "A033";
pub const NEEDS_TYPE: &str = "A034";
pub const NOT_OPTIONAL: &str = "A035";
pub const BAD_OPERAND: &str = "A036";
pub const BAD_PATTERN: &str = "A037";
pub const DUPLICATE_LOCAL: &str = "A038";
pub const LOOP_CONTROL: &str = "A039";
pub const RESERVED_NAME: &str = "A040";
pub const FAILURE_TYPE: &str = "A041";
pub const ASSIGN_CAPTURED: &str = "A042";
pub const TOO_DEEP: &str = "A043";
pub const POLY_RECURSION: &str = "A044";
pub const INOUT_DEFAULT: &str = "A045";
pub const NOT_A_CALL: &str = "A046";
pub const DUPLICATE_KEY: &str = "A047";
pub const NOT_NARROWED: &str = "A048";
pub const UNMARKED_FAILURE: &str = "A049";
pub const MISSING_RETURN: &str = "A050";
pub const OVERLAPPING_PLACES: &str = "A051";
pub const NOT_ASSIGNED: &str = "A052";
pub const ASSIGNED_TWICE: &str = "A053";

// Warnings: advice, reported beside the errors (`src/advice.rs`).
pub const INOUT_NOT_CHANGED: &str = "W001";
pub const FAILS_IGNORED: &str = "W002";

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

/// Every code this crate reports, in code order: the `A` errors, then the `W` warnings.
pub const CODES: &[Code] = &[
    error(UNKNOWN_NAME, "A name that is not in scope"),
    error(UNKNOWN_TYPE, "A type name that is not declared, imported or built in"),
    error(DUPLICATE_DECL, "Two declarations of one name in a file"),
    error(CLASH, "A name two of your sources give, used without saying which"),
    error(USE_UNRESOLVED, "A `use` that names no file, package or exported name"),
    error(USE_CYCLE, "Files that import each other in a cycle"),
    error(MISMATCH, "A value of one type where another is expected"),
    error(NUM_MIX, "Two number types in one operation"),
    error(LITERAL_RANGE, "A literal that does not fit the type its place needs"),
    error(NO_FUNCTION, "No function of that name takes this first argument"),
    error(ARITY, "The wrong number of arguments or parameters"),
    error(
        LABEL,
        "A label a record, union case or `with` does not have, or is missing or repeated",
    ),
    error(
        INOUT_MARK,
        "An `inout` parameter passed without `&`, or `&` on a plain parameter",
    ),
    error(
        FAIL_CONTEXT,
        "`fail` or `try` where the function cannot fail with that type",
    ),
    error(NONE_COMPARE, "A comparison with `none` of a value that is not optional"),
    error(NESTED_OPTIONAL, "An optional of an optional"),
    error(STRING_LENGTH, "`<s>.length`: say which unit you mean"),
    error(PROPERTY_CALLED, "A property such as `count` called with parentheses"),
    error(
        INTERP_TYPE,
        "A value of a type `{...}` cannot print, or a bad format for it",
    ),
    error(
        MAP_COMPOUND,
        "`<m>[<k>] += <v>` or a changing call on a map read: use `default:`",
    ),
    error(NOT_BOOL, "A condition that is not `bool`"),
    error(NOT_EXHAUSTIVE, "A `match` that leaves a case uncovered"),
    error(MATCH_ARMS, "A duplicate `match` arm, or an arm after `_`"),
    error(CANNOT_INFER, "A generic call whose arguments do not settle its types"),
    error(
        OPAQUE,
        "An operation on a type parameter that only allows moving and `==`",
    ),
    error(
        NOT_ASSIGNABLE,
        "An assignment or change to something that is not a `var` place",
    ),
    error(FOR_SOURCE, "A `for` over something that is not a list, map or range"),
    error(
        CAPACITY,
        "A list `max` that is not a literal or constant, or a larger list in a smaller place",
    ),
    error(NEG_EXPONENT, "An integer `**` with a negative literal exponent"),
    error(TYPE_CYCLE, "An alias or record that contains itself"),
    error(
        CONST_RULE,
        "A constant that depends on itself, calls a failing function or breaks a default's rule",
    ),
    error(
        FN_VALUE,
        "A generic or overloaded function used by name where the place does not fix its type",
    ),
    error(NO_MEMBER, "A field, member or case the type does not have"),
    error(NEEDS_TYPE, "An expression whose type the place does not give"),
    error(NOT_OPTIONAL, "`?.` or `??` on a value that is not optional"),
    error(BAD_OPERAND, "An operator applied to a type it does not take"),
    error(BAD_PATTERN, "A pattern that does not fit what is matched"),
    error(DUPLICATE_LOCAL, "A local declared twice in one scope"),
    error(LOOP_CONTROL, "`break` or `continue` outside a loop"),
    error(RESERVED_NAME, "A declaration of a built-in type name or `core`"),
    error(
        FAILURE_TYPE,
        "A failing function where a non-failing one is needed, or failure types that differ",
    ),
    error(ASSIGN_CAPTURED, "A lambda assigning a variable from around it"),
    error(TOO_DEEP, "Expressions and statements nested more than 150 levels deep"),
    error(
        POLY_RECURSION,
        "A generic function that calls itself, directly or through others, at a growing type",
    ),
    error(INOUT_DEFAULT, "An `inout` parameter with a default"),
    error(NOT_A_CALL, "An expression statement that is not a call"),
    error(DUPLICATE_KEY, "The same constant key twice in a map literal"),
    error(
        NOT_NARROWED,
        "An optional used as a plain value where no test has ruled out `none`",
    ),
    error(
        UNMARKED_FAILURE,
        "A failing call that is neither marked `try` nor taken apart with `match`",
    ),
    error(
        MISSING_RETURN,
        "A function that gives a value, with a path that ends without returning",
    ),
    error(
        OVERLAPPING_PLACES,
        "A place changed by a call and named again in the same call",
    ),
    error(
        NOT_ASSIGNED,
        "A `let x: T` read, or left, before every path has assigned it",
    ),
    error(ASSIGNED_TWICE, "A `let x: T` assigned more than once, or inside a loop"),
    warning(INOUT_NOT_CHANGED, "An `inout` parameter the function never changes"),
    warning(
        FAILS_IGNORED,
        "A private failing function whose every caller ignores the reason: an optional is simpler",
    ),
];

pub fn registry() -> Registry {
    let mut r = Registry::new();
    r.add_all(CODES).expect("codes are unique and well formed");
    r
}
