//! What the dialog that holds a write says of it (bench/HOST.md `[host.approval]`): exactly what would be sent, whole.
//! A character that would read differently from what is sent is written as its code point, and text that runs right to
//! left is shown a second time in the order it is sent.

use std::sync::Arc;
use wb_base::{Value, canonical, sha256_hex};

/// Why a request is put to the person.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeldFor {
    /// It may change something.
    Write,
    /// The Program says it only reads, and nothing else does.
    UnvouchedRead,
}

/// One write, in the words the dialog shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Written {
    /// What the person is to know before all else.
    pub warning: Option<&'static str>,
    /// Where it goes, short enough for a button.
    pub destination: String,
    /// What the request holds in all, said where it is always in sight.
    pub size: String,
    /// What is sent ahead of the body, a label and a value each; a value may have several lines.
    pub fields: Vec<(&'static str, String)>,
    /// The body, or for a request of a kind the dialog does not know each of its `Bytes`.
    pub bodies: Vec<Body>,
    /// What is shown under the body: it may be long, and would push a short body out of sight.
    pub after: Vec<(&'static str, String)>,
}

/// Bytes of a request as the dialog shows them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Body {
    /// What is said above them.
    pub note: String,
    /// The text; `None` for no bytes and for bytes that are not text.
    pub text: Option<String>,
    /// The text has some that runs right to left, which a screen puts in another order than it is sent in.
    pub reorders: bool,
}

/// The fields of a `Fetch` record. A request with any other is one this dialog does not know, and is shown as JSON.
const FETCH_FIELDS: [&str; 8] = ["to", "method", "path", "query", "headers", "body", "want", "tag"];

/// The fields of an `Invoke` record, known the same way.
const INVOKE_FIELDS: [&str; 3] = ["to", "input", "tag"];

/// Said of a tool call the Program calls a read where nothing else does.
const UNVOUCHED: &str = "The Program says this tool only reads. The tool\u{2019}s server does not say so.";

/// The most levels an input is indented: deeper ones keep this, so that a small input cannot make a huge text.
const MOST_INDENT: usize = 16;

/// Where a request of this kind is not to be told.
const NOWHERE: &str = "this destination";

fn has_only(request: &Value, known: &[&str]) -> bool {
    matches!(request, Value::Object(o) if o.iter().all(|(k, _)| known.contains(&k.as_str())))
}

/// The words for `request`, a request of kind `kind` as the log writes it, `held` the bytes a hash in it names.
pub fn written(kind: &str, request: &Value, why: HeldFor, held: &dyn Fn(&str) -> Option<Arc<Vec<u8>>>) -> Written {
    let words = match kind {
        "Invoke" => tool_call(request, held),
        _ => fetch(kind, request, held),
    };
    Written {
        warning: (why == HeldFor::UnvouchedRead).then_some(UNVOUCHED),
        ..words
    }
}

/// A tool call: the server, the tool and the input as it is sent, over lines.
fn tool_call(request: &Value, held: &dyn Fn(&str) -> Option<Arc<Vec<u8>>>) -> Written {
    let name = |key: &str| request.get("to").and_then(|t| t.get(key)).and_then(Value::as_str);
    let (server, tool) = (name("server"), name("name"));
    let destination = match (server, tool) {
        (Some(s), Some(t)) => format!("{}: {}", line(s), line(t)),
        _ => NOWHERE.to_owned(),
    };
    let input = wb_host::mcp::input(request).filter(|_| has_only(request, &INVOKE_FIELDS));
    let (Some(server), Some(tool), Some(input)) = (server, tool, input) else {
        return unknown("Invoke", request, destination, held);
    };
    let sent = canonical(&input);
    let shown = over_lines(&sent);
    let lines = counted(shown.split('\n').count(), "line");
    Written {
        warning: None,
        destination,
        size: format!("An input of {}", counted(sent.len(), "byte")),
        fields: vec![("Server", line(server)), ("Tool", line(tool))],
        bodies: vec![Body {
            note: format!("Input, over {lines}:"),
            text: Some(visible(&shown)),
            reorders: sent.chars().any(runs_right_to_left),
        }],
        after: Vec::new(),
    }
}

/// Canonical JSON over indented lines. Only line breaks and spaces are added, none inside a string.
fn over_lines(json: &str) -> String {
    let mut out = String::with_capacity(json.len() * 2);
    let (mut depth, mut in_string, mut escaped) = (0_usize, false, false);
    let new_line = |out: &mut String, depth: usize| {
        out.push('\n');
        out.extend(std::iter::repeat_n("  ", depth.min(MOST_INDENT)));
    };
    let mut chars = json.chars().peekable();
    while let Some(c) = chars.next() {
        if in_string {
            out.push(c);
            in_string = escaped || c != '"';
            escaped = !escaped && c == '\\';
            continue;
        }
        match c {
            '{' | '[' => {
                out.push(c);
                // an empty one stays on its line
                if let Some(end) = chars.next_if(|n| matches!(n, '}' | ']')) {
                    out.push(end);
                } else {
                    depth += 1;
                    new_line(&mut out, depth);
                }
            }
            '}' | ']' => {
                depth = depth.saturating_sub(1);
                new_line(&mut out, depth);
                out.push(c);
            }
            ',' => {
                out.push(c);
                new_line(&mut out, depth);
            }
            ':' => out.push_str(": "),
            _ => {
                in_string = c == '"';
                out.push(c);
            }
        }
    }
    out
}

fn fetch(kind: &str, request: &Value, held: &dyn Fn(&str) -> Option<Arc<Vec<u8>>>) -> Written {
    let to = request.get("to");
    let origin = to.and_then(|t| t.get("origin")).and_then(Value::as_str);
    let secret = to.and_then(|t| t.get("auth")).and_then(secret);
    let destination = match (origin, &secret) {
        (Some(o), Some((name, _))) => format!("{} with the secret {}", line(o), line(name)),
        (Some(o), None) => line(o),
        (None, _) => NOWHERE.to_owned(),
    };
    let (Some(origin), true, "Fetch") = (origin, has_only(request, &FETCH_FIELDS), kind) else {
        return unknown(kind, request, destination, held);
    };
    let text = |v: &Value, key: &str| v.get(key).and_then(Value::as_str).unwrap_or("").to_owned();
    let pairs = |name: &str| request.get(name).and_then(Value::as_array).unwrap_or_default();
    // quoted, so that a space at an end and an empty value can be seen
    let quoted = |s: String| line(&canonical(&Value::string(s)));
    let mut fields = vec![
        ("To", line(origin)),
        ("Method", line(&text(request, "method").to_uppercase())),
        ("Path", quoted(text(request, "path"))),
    ];
    let query: Vec<String> = pairs("query")
        .iter()
        .map(|p| format!("{} = {}", quoted(text(p, "name")), quoted(text(p, "value"))))
        .collect();
    let headers: Vec<String> = pairs("headers")
        .iter()
        .map(|p| format!("{}: {}", line(&text(p, "name")), quoted(text(p, "value"))))
        .collect();
    let hash = text(request, "body");
    let none = hash.is_empty() || hash == sha256_hex(b"");
    let body = held(&hash).or_else(|| none.then(Default::default));
    let size = fetch_size(query.len(), headers.len(), body.as_ref().map(|b| b.len()));
    if !query.is_empty() {
        fields.push(("Query", query.join("\n")));
    }
    let mut after = Vec::new();
    if !headers.is_empty() {
        after.push(("Headers", headers.join("\n")));
    }
    if let Some((name, header)) = &secret {
        let carried = header
            .as_deref()
            .map_or_else(|| "Authorization: Bearer".to_owned(), line);
        after.push((
            "Secret",
            format!(
                "The secret {} is added as {carried}. Its value is not shown.",
                line(name)
            ),
        ));
    }
    Written {
        warning: None,
        destination,
        size,
        fields,
        bodies: vec![body.map_or_else(gone, |b| body_of("Body", &b))],
        after,
    }
}

/// A request of a kind the dialog does not know: its canonical JSON, and the bytes each hash in it names. Its
/// destination's limit is left out, as the dialog shows none.
fn unknown(kind: &str, request: &Value, destination: String, held: &dyn Fn(&str) -> Option<Arc<Vec<u8>>>) -> Written {
    let mut shown = request.clone();
    if let Value::Object(fields) = &mut shown
        && let Some(to) = fields.get("to").map(wb_host::without_limit)
    {
        fields.insert("to".to_owned(), to);
    }
    let json = canonical(&shown);
    let mut found = Vec::new();
    named_bytes("", &shown, held, &mut found);
    let data: usize = found.iter().map(|(_, b)| b.len()).sum();
    let size = format!(
        "A request of {} and {} of data",
        counted(json.len(), "byte"),
        counted(data, "byte")
    );
    Written {
        warning: None,
        destination,
        size,
        fields: vec![("Kind", line(kind)), ("Request", visible(&json))],
        bodies: found.iter().map(|(at, b)| body_of(&line(at), b)).collect(),
        after: Vec::new(),
    }
}

/// Every string of `v` that names held bytes, with where it is.
fn named_bytes(
    at: &str,
    v: &Value,
    held: &dyn Fn(&str) -> Option<Arc<Vec<u8>>>,
    found: &mut Vec<(String, Arc<Vec<u8>>)>,
) {
    let under = |name: &str| {
        if at.is_empty() {
            name.to_owned()
        } else {
            format!("{at}.{name}")
        }
    };
    match v {
        Value::String(s) => found.extend(held(s).map(|b| (at.to_owned(), b))),
        Value::Object(o) => o.iter().for_each(|(k, v)| named_bytes(&under(k), v, held, found)),
        Value::Array(a) => a
            .iter()
            .enumerate()
            .for_each(|(i, v)| named_bytes(&under(&i.to_string()), v, held, found)),
        _ => {}
    }
}

/// `n` of `one`: `no headers`, `1 header`, `30 headers`.
fn counted(n: usize, one: &str) -> String {
    match n {
        0 => format!("no {one}s"),
        1 => format!("1 {one}"),
        n => format!("{} {one}s", thousands(n)),
    }
}

fn fetch_size(query: usize, headers: usize, body: Option<usize>) -> String {
    let body = match body {
        None => "a body that cannot be shown".to_owned(),
        Some(0) => "no body".to_owned(),
        Some(n) => format!("a body of {}", counted(n, "byte")),
    };
    let held = format!("{} and {body}", counted(headers, "header"));
    match query {
        0 => held,
        n => format!("{}, {held}", counted(n, "query value")),
    }
}

/// An `auth`'s secret name, and the header that carries it when that is not `Authorization: Bearer`.
fn secret(auth: &Value) -> Option<(String, Option<String>)> {
    let case = auth.get("bearer").or_else(|| auth.get("header"))?;
    let name = case.get("key")?.get("name")?.as_str()?.to_owned();
    let header = case.get("name").and_then(Value::as_str).map(str::to_owned);
    Some((name, header))
}

/// A body that is not held any more: the store drops none, so this is a fault, and it is not said to be no body.
fn gone() -> Body {
    Body {
        note: "The body cannot be shown: its bytes are gone. Do not send this.".to_owned(),
        text: None,
        reorders: false,
    }
}

fn body_of(label: &str, body: &[u8]) -> Body {
    let said = |note: String| Body {
        note,
        text: None,
        reorders: false,
    };
    if body.is_empty() {
        return said(format!("No {}.", label.to_lowercase()));
    }
    let size = counted(body.len(), "byte");
    let Ok(text) = std::str::from_utf8(body) else {
        return said(format!(
            "{label}: {size} that are not text. SHA-256 {}",
            sha256_hex(body)
        ));
    };
    let lines = counted(text.split('\n').count(), "line");
    Body {
        note: format!("{label}: {size}, {lines}."),
        text: Some(visible(text)),
        reorders: text.chars().any(runs_right_to_left),
    }
}

fn thousands(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// The marks around a code point written out. The first is itself written out where the text has it, so that every
/// one on the screen is the dialog's.
const OPEN: char = '\u{27e8}';
const CLOSE: char = '\u{27e9}';

/// `text` as it is shown, its line breaks kept.
pub fn visible(text: &str) -> String {
    escaped(text, true)
}

/// `text` as one line.
pub fn line(text: &str) -> String {
    escaped(text, false)
}

fn escaped(text: &str, breaks: bool) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if c == OPEN || (hidden(c) && !(breaks && c == '\n')) {
            out.push(OPEN);
            out.push_str(&format!("U+{:04X}", u32::from(c)));
            out.push(CLOSE);
        } else {
            out.push(c);
        }
    }
    out
}

/// Whether a screen draws nothing for `c`, draws it as a plain space, or lets it move what is around it or draw over
/// its neighbor: controls, format and bidirectional marks, variation selectors, spaces but U+0020, code points with no
/// drawing of their own and the overlay marks. Ordinary accents are left.
fn hidden(c: char) -> bool {
    let n = u32::from(c);
    c.is_control()
        || (c.is_whitespace() && c != ' ')
        || matches!(
            n,
            0x00AD | 0x034F | 0x061C | 0x115F | 0x1160 | 0x17B4 | 0x17B5 | 0x180B..=0x180F | 0x200B..=0x200F
                | 0x2028..=0x202E | 0x2060..=0x206F | 0x2800 | 0x3164 | 0xE000..=0xF8FF | 0xFE00..=0xFE0F | 0xFEFF
                | 0xFFA0 | 0xFFF0..=0xFFFC | 0x110BD | 0x110CD | 0x13430..=0x1345F | 0x16FE4 | 0x1BCA0..=0x1BCA3
                | 0x1D159 | 0x1D173..=0x1D17A | 0xE0000..=0xE0FFF | 0xF0000..=0x10FFFF
                // the marks that strike or ring the character before them
                | 0x0334..=0x0338 | 0x20D0..=0x20FF
        )
        || n & 0xFFFE == 0xFFFE
        || (0xFDD0..=0xFDEF).contains(&n)
}

fn runs_right_to_left(c: char) -> bool {
    matches!(u32::from(c), 0x0590..=0x08FF | 0xFB1D..=0xFDFF | 0xFE70..=0xFEFF | 0x10800..=0x10FFF | 0x1E800..=0x1EFFF)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(json: &str) -> Value {
        wb_base::parse(json).expect("JSON")
    }

    #[test]
    fn every_character_that_reads_otherwise_is_written_out() {
        for c in [
            '\t', '\r', '\u{0}', '\u{7f}', '\u{a0}', '\u{ad}', '\u{200b}', '\u{202e}', '\u{2066}', '\u{feff}',
        ] {
            let want = format!("\u{27e8}U+{:04X}\u{27e9}", u32::from(c));
            assert_eq!(visible(&c.to_string()), want);
        }
        for c in [
            '\u{fe0f}',
            '\u{e0041}',
            '\u{2028}',
            '\u{3000}',
            '\u{e000}',
            '\u{ffff}',
            '\u{27e8}',
            // draw nothing, or over a neighbor
            '\u{16fe4}',
            '\u{1d159}',
            '\u{fffc}',
            '\u{334}',
            '\u{338}',
            '\u{20d0}',
            '\u{20e5}',
            '\u{20ff}',
        ] {
            assert_ne!(visible(&c.to_string()), c.to_string(), "{:x}", u32::from(c));
        }
        // ordinary accents stay
        for c in ['\u{300}', '\u{301}', '\u{333}', '\u{339}', '\u{2100}'] {
            assert_eq!(visible(&c.to_string()), c.to_string(), "{:x}", u32::from(c));
        }
        assert_eq!(visible("a b\n\u{e9}\u{4e2d}\u{5d0}"), "a b\n\u{e9}\u{4e2d}\u{5d0}");
        assert_eq!(line("a\nb"), "a\u{27e8}U+000A\u{27e9}b");
    }

    #[test]
    fn a_kind_the_dialog_does_not_know_is_shown_whole_as_its_json() {
        let call = request(r#"{"to": {"origin": "https://t.example"}, "name": "send\u202e", "arguments": "{}"}"#);
        for kind in ["Call", "Fetch"] {
            let w = written(kind, &call, HeldFor::Write, &|_| None);
            let all = w.fields.iter().map(|(_, v)| v.as_str()).collect::<String>();
            assert!(
                all.contains("\"arguments\":\"{}\"") && all.contains("\"name\""),
                "{all}"
            );
            assert!(all.contains("U+202E") && !all.contains('\u{202e}'), "{all}");
            assert_eq!(w.destination, "https://t.example");
        }
        let bare = written("Call", &request(r#"{"tool": "x"}"#), HeldFor::Write, &|_| None);
        assert_eq!(bare.destination, "this destination");
    }

    #[test]
    fn a_body_whose_bytes_are_gone_is_never_said_to_be_none() {
        let to = |hash: &str| {
            let to = format!(r#"{{"to": {{"origin": "https://a.example"}}, "method": "post", "body": "{hash}"}}"#);
            written("Fetch", &request(&to), HeldFor::Write, &|_| None)
        };
        let gone = to(&sha256_hex(b"pay"));
        assert_eq!(gone.size, "no headers and a body that cannot be shown");
        assert_eq!(
            gone.bodies[0].note,
            "The body cannot be shown: its bytes are gone. Do not send this."
        );
        for empty in [to(""), to(&sha256_hex(b""))] {
            assert_eq!(
                (empty.size.as_str(), empty.bodies[0].note.as_str()),
                ("no headers and no body", "No body.")
            );
        }
    }

    #[test]
    fn a_header_secret_names_its_header_and_an_origin_its_secret() {
        let r = request(
            r#"{"to": {"origin": "https://k.example", "auth": {"header": {"name": "X-Key", "key": {"name": "k"}}}},
                "method": "delete", "path": "/a ", "query": [], "headers": [], "body": "", "want": [], "tag": ""}"#,
        );
        let w = written("Fetch", &r, HeldFor::Write, &|_| None);
        assert_eq!(w.destination, "https://k.example with the secret k");
        assert!(
            w.after.iter().any(|(l, v)| *l == "Secret" && v.contains("X-Key")),
            "{w:?}"
        );
        assert_eq!(w.bodies[0].note, "No body.");
    }

    #[test]
    fn text_that_runs_right_to_left_is_said_to() {
        assert!(body_of("Body", "abc \u{5d0}".as_bytes()).reorders);
        assert!(!body_of("Body", b"abc").reorders);
    }

    #[test]
    fn the_bytes_of_a_kind_the_dialog_does_not_know_are_shown_as_a_body_is() {
        let r =
            request(r#"{"to": {"origin": "https://t.example", "limit": {"perHour": 3}}, "parts": [{"data": "h1"}]}"#);
        let w = written("Upload", &r, HeldFor::Write, &|h| {
            (h == "h1").then(|| Arc::new(b"secret\xe2\x80\xae".to_vec()))
        });
        assert_eq!(w.bodies.len(), 1);
        assert!(w.bodies[0].note.starts_with("parts.0.data: "), "{w:?}");
        assert!(
            w.bodies[0].text.as_deref().is_some_and(|t| t.starts_with("secret")),
            "{w:?}"
        );
        let json = &w.fields[1].1;
        assert!(!json.contains("limit"), "{json}");
    }

    fn invoke(input: &str) -> Value {
        let to = r#"{"server": "Desk", "name": "file-it", "effect": "writes", "limit": {"perHour": 3}}"#;
        Value::object([
            ("to", request(to)),
            ("input", Value::string(input)),
            ("tag", Value::string("t")),
        ])
    }

    fn tool_call(input: &str) -> Written {
        written("Invoke", &invoke(input), HeldFor::Write, &|_| None)
    }

    fn shown(w: &Written) -> &str {
        w.bodies[0].text.as_deref().expect("the input's text")
    }

    #[test]
    fn a_tool_call_is_its_server_its_tool_and_its_input_over_lines() {
        let w = tool_call(r#"{"b": [1, {}, []], "a": "x, {y}: \"z\\"}"#);
        assert_eq!(w.destination, "Desk: file-it");
        assert_eq!(
            w.fields,
            [("Server", "Desk".to_owned()), ("Tool", "file-it".to_owned())]
        );
        assert_eq!(w.size, "An input of 35 bytes");
        assert_eq!(w.bodies.len(), 1);
        assert_eq!(w.bodies[0].note, "Input, over 8 lines:");
        assert_eq!(
            shown(&w),
            "{\n  \"a\": \"x, {y}: \\\"z\\\\\",\n  \"b\": [\n    1,\n    {},\n    []\n  ]\n}"
        );
        assert!(w.after.is_empty() && w.warning.is_none());
        assert_eq!(tool_call("{}").bodies[0].note, "Input, over 1 line:");
    }

    #[test]
    fn what_is_shown_of_an_input_is_what_the_call_sends() {
        for input in [
            r#"{"n": 1.50, "big": 1e300, "s": "a\nb\tc d  e ", "": {"__proto__": [true, false, null]}}"#,
            r#"{"z": -0, "a": [[[]], {"k": ",:{}[]\"\\"}], "é": "中"}"#,
        ] {
            let call = wb_host::mcp_artifact::call(&invoke(input)).expect("a call");
            let call = request(&call);
            let sent = call.get("input").and_then(Value::as_str).expect("input");
            let w = tool_call(input);
            assert_eq!(canonical(&request(shown(&w))), sent);
            // every byte sent is on the screen: only space outside strings is added
            let mut rest = shown(&w).chars();
            assert!(sent.chars().all(|c| rest.any(|s| s == c)), "{sent}");
        }
    }

    #[test]
    fn an_input_is_written_out_by_the_rules_of_a_body() {
        let w = tool_call("{\"a\u{202e}\": \"x\u{200b}\u{a0}\u{27e8}\u{2028}\u{5d0}\"}");
        let text = shown(&w);
        for code in ["U+202E", "U+200B", "U+00A0", "U+27E8", "U+2028"] {
            assert!(text.contains(code), "{code}: {text}");
        }
        assert!(!text.contains(['\u{202e}', '\u{200b}', '\u{a0}', '\u{2028}']));
        assert!(w.bodies[0].reorders);
        assert!(!tool_call("{}").bodies[0].reorders);
    }

    #[test]
    fn a_deeply_nested_input_is_not_indented_without_end() {
        let input = format!(
            "{{\"a\": {}{}{}}}",
            "[".repeat(200),
            "1,".repeat(499) + "1",
            "]".repeat(200)
        );
        let w = tool_call(&input);
        let widest = shown(&w).lines().map(|l| l.len() - l.trim_start().len()).max();
        assert_eq!(widest, Some(32));
        assert_eq!(request(shown(&w)), request(&input));
    }

    #[test]
    fn a_tool_call_with_anything_the_dialog_does_not_know_is_an_unknown_kind() {
        let mut more = invoke("{}");
        if let Value::Object(fields) = &mut more {
            fields.insert("files".to_owned(), Value::string("f"));
        }
        for odd in [more, invoke("[]"), invoke("nonsense")] {
            let w = written("Invoke", &odd, HeldFor::Write, &|_| None);
            assert_eq!(w.fields[0], ("Kind", "Invoke".to_owned()), "{w:?}");
            assert_eq!(w.destination, "Desk: file-it");
            assert!(w.fields[1].1.contains("\"input\""), "{w:?}");
        }
        let bare = written("Invoke", &request(r#"{"input": "{}"}"#), HeldFor::Write, &|_| None);
        assert_eq!(
            (bare.fields[0].0, bare.destination.as_str()),
            ("Kind", "this destination")
        );
    }

    #[test]
    fn a_read_nobody_vouches_for_says_so() {
        let said = "The Program says this tool only reads. The tool\u{2019}s server does not say so.";
        for r in [invoke("{}"), invoke("[]")] {
            let w = written("Invoke", &r, HeldFor::UnvouchedRead, &|_| None);
            assert_eq!(w.warning, Some(said));
            assert_eq!(written("Invoke", &r, HeldFor::Write, &|_| None).warning, None);
        }
    }
}
