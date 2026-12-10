//! What follows the `:` in `{<x>:<format>}` (`[str.fixed]`, `[str.commas]`, `[str.hex]`): `.<n>`,
//! `,`, `,.<n>`, or a hex `x`/`X`, `0<w>x`/`0<w>X`. The parser refuses a shape it does not know
//! (E012); this is the reading of one the shape allows, and the checker refuses the ranges it
//! does not allow. One definition, read by the checker and every engine.

/// The most decimal places `{<x>:.<n>}` takes, as JavaScript's `toFixed`.
pub const MAX_DECIMALS: usize = 100;

/// The most digits `{<n>:0<w>x}` pads to (`[str.hex]`).
pub const MAX_HEX_WIDTH: usize = 16;

/// What `{<n>:x}` asks for: the digits' case and the zero-pad width.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hex {
    /// `X` prints the digits upper case, `x` lower.
    pub upper: bool,
    /// The `<w>` of `0<w>`: pad with zeros to at least this many digits (1 to `MAX_HEX_WIDTH`);
    /// `0` is no padding. A number too large to hold is `usize::MAX`.
    pub pad: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Format {
    pub commas: bool,
    /// The `<n>` of `.<n>`; a number too large to hold is `usize::MAX`.
    pub decimals: Option<usize>,
    /// The hex of `x`/`X`, `0<w>x`/`0<w>X`; `None` for the decimal formats.
    pub hex: Option<Hex>,
}

impl Format {
    pub fn parse(spec: &str) -> Format {
        if let Some(hex) = parse_hex(spec) {
            return Format {
                hex: Some(hex),
                ..Default::default()
            };
        }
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

    /// The `<w>` of `0<w>x` when it is more than `MAX_HEX_WIDTH`.
    pub fn hex_too_wide(&self) -> Option<usize> {
        self.hex.as_ref().map(|h| h.pad).filter(|w| *w > MAX_HEX_WIDTH)
    }
}

/// `x`/`X`, `0<w>x`/`0<w>X` as the parser lets them (E012 refuses any other shape); anything else
/// is `None`, read by the decimal path as it always was.
fn parse_hex(spec: &str) -> Option<Hex> {
    let (body, upper) = if let Some(b) = spec.strip_suffix('x') {
        (b, false)
    } else {
        let b = spec.strip_suffix('X')?;
        (b, true)
    };
    let pad = match body {
        "" => 0,
        _ => {
            let digits = body.strip_prefix('0')?;
            if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            digits.parse().unwrap_or(usize::MAX)
        }
    };
    Some(Hex { upper, pad })
}
