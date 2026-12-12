//! C names for Bench names: one rule, stated once (c-export design, decision 9).
//!
//! A Bench name keeps its spelling after the Program's prefix (`csv_State`). A name that is a C
//! keyword, a name the standard headers `wb.h` includes define as a macro, or a reserved identifier
//! (`__x`, `_X`) gets a trailing `_` (`short` becomes `short_`). A name already taken in its scope gets
//! `_2`, `_3` in the order the generator meets them, which is declaration order. C is case-sensitive,
//! so names that differ only in case are distinct names and need no rule; a test holds that.

use super::HeaderError;
use std::collections::HashSet;

/// Words a member or an argument may not be: C11's keywords, C23's new ones, and the macros that
/// `<stdbool.h>`, `<stddef.h>` and `<stdint.h>` (which `wb.h` includes) define.
const RESERVED: &[&str] = &[
    "auto",
    "break",
    "case",
    "char",
    "const",
    "continue",
    "default",
    "do",
    "double",
    "else",
    "enum",
    "extern",
    "float",
    "for",
    "goto",
    "if",
    "inline",
    "int",
    "long",
    "register",
    "restrict",
    "return",
    "short",
    "signed",
    "sizeof",
    "static",
    "struct",
    "switch",
    "typedef",
    "union",
    "unsigned",
    "void",
    "volatile",
    "while",
    "_Alignas",
    "_Alignof",
    "_Atomic",
    "_Bool",
    "_Complex",
    "_Generic",
    "_Imaginary",
    "_Noreturn",
    "_Static_assert",
    "_Thread_local",
    "alignas",
    "alignof",
    "bool",
    "constexpr",
    "false",
    "nullptr",
    "static_assert",
    "thread_local",
    "true",
    "typeof",
    "typeof_unqual",
    "NULL",
    "offsetof",
    "noreturn",
    "wchar_t",
    "size_t",
    "ptrdiff_t",
    "max_align_t",
];

/// Whether `name` cannot stand as a C identifier of ours as it is.
pub fn reserved(name: &str) -> bool {
    RESERVED.contains(&name)
        || name.starts_with("__")
        || name
            .strip_prefix('_')
            .is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_uppercase()))
}

/// Refuses a name with no C spelling: C identifiers are ASCII letters, digits and `_`.
pub fn check_ident(name: &str) -> Result<(), HeaderError> {
    let mut chars = name.chars();
    let first_ok = chars.next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_');
    if first_ok && chars.all(|c| c.is_ascii_alphanumeric() || c == '_') {
        Ok(())
    } else {
        Err(HeaderError::new(
            format!("name `{name}`"),
            "has no C spelling: a C identifier is ASCII letters, digits and `_`, not starting with a digit",
        ))
    }
}

/// The names taken in one C scope (the file, or one struct's members, or one function's arguments).
#[derive(Default, Clone, Debug)]
pub struct Scope {
    taken: HashSet<String>,
}

impl Scope {
    pub fn new() -> Scope {
        Scope::default()
    }

    /// `want` if free, else `want_2`, `want_3`, ...: the name is now taken.
    pub fn claim(&mut self, want: &str) -> String {
        let mut name = want.to_string();
        let mut n = 2;
        while !self.taken.insert(name.clone()) {
            name = format!("{want}_{n}");
            n += 1;
        }
        name
    }

    /// Takes a name that must stay as it is (`run`, `is`), so a Bench name that spells it moves.
    pub fn reserve(&mut self, name: &str) {
        self.taken.insert(name.to_string());
    }

    /// A member or argument for the Bench name `bench`: the keyword rule, then the collision rule.
    pub fn member(&mut self, bench: &str) -> Result<String, HeaderError> {
        check_ident(bench)?;
        let base = if reserved(bench) {
            format!("{bench}_")
        } else {
            bench.to_string()
        };
        Ok(self.claim(&base))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keywords_and_reserved_names_get_a_trailing_underscore() {
        let mut s = Scope::new();
        for (bench, c) in [
            ("short", "short_"),
            ("default", "default_"),
            ("bool", "bool_"),
            ("NULL", "NULL_"),
            ("_Foo", "_Foo_"),
            ("__x", "__x_"),
            ("plain", "plain"),
            ("_lower", "_lower"),
        ] {
            assert_eq!(s.member(bench).as_deref(), Ok(c), "{bench}");
        }
    }

    #[test]
    fn a_name_taken_in_its_scope_counts_up_in_the_order_met() {
        let mut s = Scope::new();
        let got: Vec<String> = ["short", "short_", "short", "x", "x"]
            .iter()
            .map(|n| s.member(n).expect("a name"))
            .collect();
        assert_eq!(got, ["short_", "short__2", "short__3", "x", "x_2"]);
        let mut u = Scope::new();
        u.reserve("is");
        assert_eq!(u.member("is").as_deref(), Ok("is_2"));
    }

    #[test]
    fn names_differing_only_by_case_are_two_names() {
        let mut s = Scope::new();
        assert_eq!(s.member("Foo").as_deref(), Ok("Foo"));
        assert_eq!(s.member("foo").as_deref(), Ok("foo"));
        assert_eq!(s.member("FOO").as_deref(), Ok("FOO"));
    }

    #[test]
    fn a_name_with_no_c_spelling_is_refused() {
        for bad in ["naïve", "1x", "", "a-b"] {
            assert!(check_ident(bad).is_err(), "{bad:?}");
        }
        assert!(check_ident("_a1").is_ok());
    }
}
