//! The URL form: `wb:<verb>?<arg>=<value>&...`, values percent-encoded as `encodeURIComponent` does.

use crate::command::{Arg, Command, Value};
use crate::error::{U001, U004, U009, U012, U013, VerbError, nearest};
use crate::verb::{Surface, VERBS, Verb};

/// `decodeURIComponent`: `%XX` sequences are UTF-8 bytes; `+` is a plus. A cut or invalid sequence is an error.
pub fn decode(s: &str) -> Result<String, VerbError> {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = s.get(i + 1..i + 3).filter(|h| h.bytes().all(|b| b.is_ascii_hexdigit()));
            let Some(hex) = hex else {
                return Err(VerbError::new(
                    U009,
                    format!("malformed percent-encoding in `{s}`: `%` needs two hex digits"),
                    "write a literal % as %25",
                ));
            };
            out.push(u8::from_str_radix(hex, 16).expect("two hex digits"));
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).map_err(|_| {
        VerbError::new(
            U009,
            format!("malformed percent-encoding in `{s}`: the bytes are not UTF-8"),
            "encode text as UTF-8, one %XX per byte",
        )
    })
}

fn encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~/,:;@".contains(&b) {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// The refusal of `<name>=#...` where `fence_args` (possibly none) say no fence is meant.
pub(crate) fn fence_refused(name: &str, fence_args: &[&str]) -> VerbError {
    if fence_args.is_empty() {
        VerbError::new(
            U013,
            format!("`{name}=#...`: a `#` names a fence of a book page, and a command has none"),
            format!("quote the value to mean a literal #: {name}=\"#...\" (in a URL, write %23)"),
        )
    } else {
        VerbError::new(
            U013,
            format!(
                "`{name}=#...`: a `#` names a fence only for {}= (write `%23` for a literal `#`)",
                fence_args.join("=, ")
            ),
            "write %23 for a literal #, or give the fence to one of those arguments",
        )
    }
}

/// The verb a word names on a surface: unknown (with the nearest verb), or known but not carried there.
pub(crate) fn verb_on(word: &str, surface: Surface) -> Result<Verb, VerbError> {
    let on_surface = || VERBS.iter().filter(|s| s.surfaces.allows(surface)).map(|s| s.name);
    match Verb::from_name(word) {
        Some(v) if v.spec().surfaces.allows(surface) => Ok(v),
        Some(v) => Err(VerbError::new(
            U012,
            format!("`{}` is not a {} verb", v.name(), surface.name()),
            format!(
                "a {} carries: {}",
                surface.name(),
                on_surface().collect::<Vec<_>>().join(", ")
            ),
        )),
        None => {
            let names: Vec<&str> = on_surface().collect();
            let tip = match nearest(word, on_surface()) {
                Some(near) => format!("did you mean `{near}`?"),
                None => "`names` lists what a run can address; the verbs are listed in the message".to_owned(),
            };
            Err(VerbError::new(
                U001,
                format!("unknown verb `{word}` (verbs: {})", names.join(", ")),
                tip,
            ))
        }
    }
}

/// Parses `wb:<verb>?<query>` for a surface. A `#<id>` value is refused (see [`parse_url_with`]).
pub fn parse_url(url: &str, surface: Surface) -> Result<Command, VerbError> {
    parse_url_with(url, surface, &[])
}

/// Like [`parse_url`], but a value written `#<id>` is a fence reference when its argument is in `fence_args`: the
/// book's rule, given by the book.
pub fn parse_url_with(url: &str, surface: Surface, fence_args: &[&str]) -> Result<Command, VerbError> {
    let Some(rest) = strip_scheme(url) else {
        return Err(VerbError::new(
            U004,
            format!("`{url}` is not a wb: URL"),
            "a URL begins wb:<verb>?<arg>=<value>",
        ));
    };
    let (word, query) = rest.split_once('?').unwrap_or((rest, ""));
    let verb = verb_on(word, surface)?;
    let spec = verb.spec();
    let mut args: Vec<Arg> = Vec::new();
    for pair in query.split('&').filter(|p| !p.is_empty()) {
        let Some((k, raw)) = pair.split_once('=').filter(|(k, _)| !k.is_empty()) else {
            return Err(VerbError::new(
                U004,
                format!("argument `{pair}` is not name=value"),
                "write name=value, joined by &",
            ));
        };
        spec.admit(&args, k)?;
        let value = match raw.strip_prefix('#') {
            Some(_) if !fence_args.contains(&k) => return Err(fence_refused(k, fence_args)),
            Some(id) => Value::Fence(decode(id)?),
            None => Value::Text(decode(raw)?),
        };
        args.push(Arg {
            name: k.to_owned(),
            value,
        });
    }
    Command::from_args(verb, args)
}

fn strip_scheme(s: &str) -> Option<&str> {
    let head = s.get(..3)?;
    head.eq_ignore_ascii_case("wb:").then(|| &s[3..])
}

/// True for a token that begins `wb:`, in any case.
pub(crate) fn is_url(token: &str) -> bool {
    strip_scheme(token).is_some()
}

impl Command {
    /// `wb:<verb>?<arg>=<value>&...`. The instant, which only a line carries, is left out. A fence reference prints
    /// as `#<id>`, raw.
    pub fn to_url(&self) -> String {
        let mut out = format!("wb:{}", self.verb.name());
        for (i, a) in self.args.iter().enumerate() {
            out.push(if i == 0 { '?' } else { '&' });
            out.push_str(&a.name);
            out.push('=');
            match &a.value {
                Value::Text(t) => out.push_str(&encode(t)),
                Value::Fence(id) => {
                    out.push('#');
                    out.push_str(&encode(id));
                }
            }
        }
        out
    }
}
