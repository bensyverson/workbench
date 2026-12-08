//! A link's target: what scheme it is and, for `wb:`, which verb it names and with what arguments.
//!
//! The treatment by scheme is the book's safety rule, so it lives here once and the renderer asks it: `wb:` is a kit
//! element routed to the core, `https:` is an anchor that opens a new tab, and every other scheme (and every
//! relative target) is shown as text. The verbs and the URL form are `wb-verbs`'; the book adds its fence references
//! and keeps to the verbs its resolver checks.

pub use wb_verbs::Verb;
use wb_verbs::{Command, Surface};

/// The arguments whose value may be `#<id>`, a fence of the page (BOOK.md `[book.fence-ref]`).
pub const FENCE_ARGS: &[&str] = &["value", "find", "with"];

/// The verbs a page's links may name: the ones the resolver checks. The run verbs (`press`, `wait`, ...) are in the
/// shared table, but a book link to one is refused until the resolver can say whether it would work.
pub const BOOK_VERBS: [Verb; 13] = [
    Verb::Open,
    Verb::Set,
    Verb::Control,
    Verb::Show,
    Verb::Reveal,
    Verb::Book,
    Verb::Edit,
    Verb::Action,
    Verb::Seek,
    Verb::Pause,
    Verb::Resume,
    Verb::Play,
    Verb::Ask,
];

/// One argument's value: the decoded text, or a reference to a fence of the same page (`#<id>`, written raw).
pub use wb_verbs::Value as ArgValue;

/// A `wb:` link that parsed: a verb and its arguments, percent-decoded, in the order written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WbLink {
    pub verb: Verb,
    pub args: Vec<(String, ArgValue)>,
}

impl WbLink {
    /// An argument's decoded text; `None` when it is absent or names a fence.
    pub fn get(&self, name: &str) -> Option<&str> {
        match self.args.iter().find(|(k, _)| k == name)?.1 {
            ArgValue::Text(ref t) => Some(t),
            ArgValue::Fence(_) => None,
        }
    }

    /// The id of the fence an argument refers to (`value=#<id>`).
    pub fn fence(&self, name: &str) -> Option<&str> {
        match self.args.iter().find(|(k, _)| k == name)?.1 {
            ArgValue::Fence(ref id) => Some(id),
            ArgValue::Text(_) => None,
        }
    }

    pub fn has(&self, name: &str) -> bool {
        self.args.iter().any(|(k, _)| k == name)
    }
}

impl From<Command> for WbLink {
    fn from(c: Command) -> WbLink {
        WbLink {
            verb: c.verb,
            args: c.args.into_iter().map(|a| (a.name, a.value)).collect(),
        }
    }
}

/// What a link's target is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    /// `wb:<verb>?...`: live. The error says what is wrong with a link that does not parse.
    Wb(Result<WbLink, String>),
    /// `https:`: an anchor that opens a new tab.
    Https(String),
    /// Any other scheme, or none: shown as the link's text, never made a link.
    Text,
}

fn scheme_is(target: &str, scheme: &str) -> bool {
    target.len() >= scheme.len()
        && target.is_char_boundary(scheme.len())
        && target[..scheme.len()].eq_ignore_ascii_case(scheme)
}

/// Sorts a link target by scheme. Only a target that begins with `wb:` or `https:` is anything but text: a leading
/// space or control character, `//host`, `http:`, `javascript:` and the rest are all text.
pub fn classify(target: &str) -> Target {
    if scheme_is(target, "wb:") {
        Target::Wb(parse_wb(target))
    } else if scheme_is(target, "https:") {
        Target::Https(target.to_owned())
    } else {
        Target::Text
    }
}

/// `decodeURIComponent`: `%XX` sequences are UTF-8 bytes; `+` is a plus. A cut or invalid sequence is an error.
pub fn decode(s: &str) -> Result<String, String> {
    wb_verbs::decode(s).map_err(|e| e.message)
}

fn parse_wb(target: &str) -> Result<WbLink, String> {
    let rest = &target[3..];
    let word = rest.split_once('?').map_or(rest, |(w, _)| w);
    if !BOOK_VERBS.iter().any(|v| v.name() == word) {
        return Err(match Verb::from_name(word) {
            Some(_) => format!("`{word}` is not a verb a book link can name yet ({})", book_verbs()),
            None => format!("unknown verb `{word}` ({})", book_verbs()),
        });
    }
    let command = wb_verbs::parse_url_with(target, Surface::Link, FENCE_ARGS).map_err(|e| e.message)?;
    Ok(command.into())
}

fn book_verbs() -> String {
    let names: Vec<&str> = BOOK_VERBS.iter().map(|v| v.name()).collect();
    format!("verbs: {}", names.join(", "))
}
