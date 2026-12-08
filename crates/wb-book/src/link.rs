//! A link's target: what scheme it is and, for `wb:`, which verb it names and with what arguments.
//!
//! The treatment by scheme is the book's safety rule, so it lives here once and the renderer asks it: `wb:` is a kit
//! element routed to the core, `https:` is an anchor that opens a new tab, and every other scheme (and every
//! relative target) is shown as text.

/// One verb of the `wb:` link vocabulary.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verb {
    Open,
    Set,
    Control,
    Action,
    Show,
    Reveal,
    Edit,
    Seek,
    Pause,
    Resume,
    Play,
    Ask,
    Book,
}

/// A verb's arguments: each of `required` must be given; exactly one of `one_of`, when it has any; `optional` may be.
pub struct VerbSpec {
    pub verb: Verb,
    pub name: &'static str,
    pub required: &'static [&'static str],
    pub one_of: &'static [&'static str],
    pub optional: &'static [&'static str],
}

/// The verbs, in the order BOOK.md lists them.
pub const VERBS: &[VerbSpec] = &[
    spec(Verb::Open, "open", &["name"], &[], &[]),
    spec(Verb::Set, "set", &["value"], &["param", "path"], &[]),
    // `control` takes `name=` and one of three forms, checked apart (see `parse_args`).
    spec(
        Verb::Control,
        "control",
        &["name"],
        &[],
        &["value", "press", "index", "hold"],
    ),
    spec(Verb::Show, "show", &["pane"], &[], &[]),
    spec(Verb::Reveal, "reveal", &["file"], &["name", "find"], &[]),
    spec(Verb::Book, "book", &["page"], &[], &["at"]),
    spec(Verb::Edit, "edit", &["file", "find", "with"], &[], &[]),
    spec(Verb::Action, "action", &["name"], &[], &[]),
    spec(Verb::Seek, "seek", &["t"], &[], &[]),
    spec(Verb::Pause, "pause", &[], &[], &[]),
    spec(Verb::Resume, "resume", &[], &[], &[]),
    spec(Verb::Play, "play", &["log"], &[], &[]),
    spec(Verb::Ask, "ask", &["q"], &[], &[]),
];

const fn spec(
    verb: Verb,
    name: &'static str,
    required: &'static [&'static str],
    one_of: &'static [&'static str],
    optional: &'static [&'static str],
) -> VerbSpec {
    VerbSpec {
        verb,
        name,
        required,
        one_of,
        optional,
    }
}

impl Verb {
    pub fn spec(self) -> &'static VerbSpec {
        VERBS.iter().find(|s| s.verb == self).expect("every verb has a spec")
    }

    pub fn name(self) -> &'static str {
        self.spec().name
    }
}

/// The arguments whose value may be `#<id>`, a fence of the page (BOOK.md `[book.fence-ref]`).
pub const FENCE_ARGS: &[&str] = &["value", "find", "with"];

/// One argument's value: the decoded text, or a reference to a fence of the same page (`#<id>`, written raw).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ArgValue {
    Text(String),
    Fence(String),
}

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
        Target::Wb(parse_wb(&target[3..]))
    } else if scheme_is(target, "https:") {
        Target::Https(target.to_owned())
    } else {
        Target::Text
    }
}

/// `decodeURIComponent`: `%XX` sequences are UTF-8 bytes; `+` is a plus. A cut or invalid sequence is an error.
pub fn decode(s: &str) -> Result<String, String> {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = s.get(i + 1..i + 3).filter(|h| h.bytes().all(|b| b.is_ascii_hexdigit()));
            let Some(hex) = hex else {
                return Err(format!("malformed percent-encoding in `{s}`: `%` needs two hex digits"));
            };
            out.push(u8::from_str_radix(hex, 16).expect("two hex digits"));
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).map_err(|_| format!("malformed percent-encoding in `{s}`: the bytes are not UTF-8"))
}

fn parse_wb(rest: &str) -> Result<WbLink, String> {
    let (verb_name, query) = rest.split_once('?').unwrap_or((rest, ""));
    let Some(spec) = VERBS.iter().find(|s| s.name == verb_name) else {
        let names: Vec<&str> = VERBS.iter().map(|s| s.name).collect();
        return Err(format!("unknown verb `{verb_name}` (verbs: {})", names.join(", ")));
    };
    let allowed: Vec<&str> = spec
        .required
        .iter()
        .chain(spec.one_of)
        .chain(spec.optional)
        .copied()
        .collect();
    let mut args: Vec<(String, ArgValue)> = Vec::new();
    for pair in query.split('&').filter(|p| !p.is_empty()) {
        let Some((k, raw)) = pair.split_once('=').filter(|(k, _)| !k.is_empty()) else {
            return Err(format!("argument `{pair}` is not name=value"));
        };
        if args.iter().any(|(a, _)| a == k) {
            return Err(format!("argument `{k}` twice"));
        }
        if !allowed.contains(&k) {
            let list = if allowed.is_empty() {
                "none".to_owned()
            } else {
                allowed.join(", ")
            };
            return Err(format!("unknown argument `{k}` for {verb_name} (arguments: {list})"));
        }
        let value = match raw.strip_prefix('#') {
            Some(_) if !FENCE_ARGS.contains(&k) => {
                return Err(format!(
                    "`{k}=#...`: a `#` names a fence only for {}= (write `%23` for a literal `#`)",
                    FENCE_ARGS.join("=, ")
                ));
            }
            Some(id) => ArgValue::Fence(decode(id)?),
            None => ArgValue::Text(decode(raw)?),
        };
        args.push((k.to_owned(), value));
    }
    let link = WbLink { verb: spec.verb, args };
    for r in spec.required {
        if !link.has(r) {
            return Err(format!("{verb_name} needs {r}="));
        }
    }
    if !spec.one_of.is_empty() {
        let given = spec.one_of.iter().filter(|k| link.has(k)).count();
        let list = spec.one_of.join("= or ");
        if given > 1 {
            return Err(format!("{verb_name} takes {list}=, not both"));
        }
        if given == 0 {
            return Err(format!("{verb_name} needs {list}="));
        }
    }
    if spec.verb == Verb::Control {
        let forms = [
            link.has("value"),
            link.has("press"),
            link.has("index") || link.has("hold"),
        ];
        if forms.iter().filter(|f| **f).count() != 1 {
            return Err("control takes one of value=, press= or index=&hold=".to_owned());
        }
        if link.has("index") != link.has("hold") {
            return Err("control index= and hold= go together".to_owned());
        }
    }
    Ok(link)
}
