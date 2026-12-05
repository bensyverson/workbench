//! What follows the `:` in `{<x>:<format>}` (`[str.fixed]`, `[str.commas]`): `.<n>`, `,` or
//! `,.<n>`. One definition, read by the checker (which refuses a bad one) and the interpreter.

/// The most decimal places `{<x>:.<n>}` takes, as JavaScript's `toFixed`.
pub const MAX_DECIMALS: usize = 100;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Format {
    pub commas: bool,
    /// The `<n>` of `.<n>`; a number too large to hold is `usize::MAX`.
    pub decimals: Option<usize>,
}

impl Format {
    pub fn parse(spec: &str) -> Format {
        let mut f = Format::default();
        let mut rest = spec;
        if let Some(r) = rest.strip_prefix(',') {
            f.commas = true;
            rest = r;
        }
        if let Some(r) = rest.strip_prefix('.')
            && !r.is_empty()
            && r.bytes().all(|b| b.is_ascii_digit())
        {
            f.decimals = Some(r.parse().unwrap_or(usize::MAX));
        }
        f
    }

    /// The `<n>` when it is more than `toFixed` takes.
    pub fn too_many_decimals(&self) -> Option<usize> {
        self.decimals.filter(|n| *n > MAX_DECIMALS)
    }
}
