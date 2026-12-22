//! What a `Tool` constant may be, what an `Invoke` must be before any place may perform it, and what a tool's answer is
//! to a Program (bench/HOST.md `[host.tool]`, `[host.invoke]`). Pure, so every place that calls a tool judges alike. No
//! message repeats a value of the request.

use crate::Destination;
use crate::ask::Stop;
use crate::limit::Limit;
use wb_base::{Value, number_text, parse};

/// The most bytes of an `Invoke`'s `input`.
pub const MOST_INPUT: usize = 256 * 1024;

/// The most texts a `ToolResult` holds (`host`'s `[String max 64]`).
pub const MOST_TEXTS: usize = 64;

/// The longest server name, in characters.
const LONGEST_SERVER: usize = 100;

/// The longest tool name.
const LONGEST_NAME: usize = 128;

/// Whether a tool changes something: `host`'s `Effect`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ToolEffect {
    Reads,
    Writes,
}

impl ToolEffect {
    /// The `Effect` member's name.
    pub fn word(self) -> &'static str {
        match self {
            ToolEffect::Reads => "reads",
            ToolEffect::Writes => "writes",
        }
    }

    /// The effect of the tool `to`: whatever does not say `reads` writes.
    pub fn of(to: &Value) -> ToolEffect {
        match to.get("effect").and_then(Value::as_str) {
            Some("reads") => ToolEffect::Reads,
            _ => ToolEffect::Writes,
        }
    }
}

fn text_of<'v>(v: &'v Value, key: &str) -> &'v str {
    v.get(key).and_then(Value::as_str).unwrap_or("")
}

/// Whether a `Tool` may hold `name`.
pub(crate) fn is_tool_name(name: &str) -> bool {
    let plain = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-');
    !name.is_empty() && name.len() <= LONGEST_NAME && name.bytes().all(plain)
}

/// Why no `Tool` may name the server `server`.
pub fn server_name_problem(server: &str) -> Option<&'static str> {
    let spaced = server.trim() != server;
    if server.is_empty() || server.chars().count() > LONGEST_SERVER || server.chars().any(char::is_control) || spaced {
        return Some("a `server` is 1 to 100 characters, with no control character and no space at an end");
    }
    None
}

/// Why a `Tool` constant cannot be called by any place.
pub fn tool_problem(to: &Value) -> Option<&'static str> {
    if let Some(why) = server_name_problem(text_of(to, "server")) {
        return Some(why);
    }
    if !is_tool_name(text_of(to, "name")) {
        return Some("a tool's `name` is 1 to 128 letters, digits, `_`, `.` or `-`");
    }
    Limit::of(to).problem()
}

/// Why no place may perform `request` (an `Invoke` as the log writes it), when `destinations` are what the run may
/// call. `None`: it may be performed.
pub fn problem(request: &Value, destinations: &[Value]) -> Option<Stop> {
    let to = request.get("to").unwrap_or(&Value::Null);
    // the whole tool but its limit, so that a tool made to read cannot pass for one the run lists as writing
    if !crate::net::holds_destination(destinations, to) {
        return Some(Stop::Failed(
            "`to` is none of the tools this run may call: the tool (its `effect` changed, or a `limit` raised or \
             removed too) changed after the run opened, or was not made in a top-level `let`. `wb check` lists them. To \
             call another: in the page, edit the text and press Run anyway on the card; headless, run it again"
                .to_string(),
        ));
    }
    if let Some(why) = tool_problem(to) {
        return Some(Stop::Failed(format!("the tool is refused: {why}")));
    }
    input(request).err()
}

/// The one JSON object `request` sends. What a place sends, and shows a person, is this value written again, so a text
/// whose meaning that would change is refused: a key twice, or a number that does not come back the same.
pub fn input(request: &Value) -> Result<Value, Stop> {
    let text = text_of(request, "input");
    if text.len() > MOST_INPUT {
        return Err(Stop::TooLarge);
    }
    let failed = |why: &str| Err(Stop::Failed(why.to_string()));
    match parse(text) {
        Err(e) if e.message.starts_with("duplicate key") => failed("`input` has a key twice in one object"),
        Ok(value @ Value::Object(_)) if numbers_come_back(text) => Ok(value),
        Ok(Value::Object(_)) => failed(
            "`input` has a number that would not be sent as written (too many digits, too large, or not a number). \
             Give a long id as a string",
        ),
        _ => failed("`input` is not one JSON object"),
    }
}

/// Whether each number written in `text`, which reads as JSON, is the number that is written again for it.
pub fn numbers_come_back(text: &str) -> bool {
    let b = text.as_bytes();
    let part = |c: &u8| c.is_ascii_digit() || matches!(c, b'-' | b'+' | b'.' | b'e' | b'E');
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'"' => {
                i += 1;
                while i < b.len() && b[i] != b'"' {
                    i += if b[i] == b'\\' { 2 } else { 1 };
                }
                i += 1;
            }
            // the reader takes `NaN` and `Infinity`, which are no JSON
            b'N' | b'I' => return false,
            b'-' | b'0'..=b'9' => {
                let end = i + b[i..].iter().take_while(|c| part(c)).count();
                let written = &text[i..end];
                let again = written.parse::<f64>().ok().map(number_text);
                if again.is_none_or(|again| decimal(written).is_none_or(|d| decimal(&again) != Some(d))) {
                    return false;
                }
                i = end;
            }
            _ => i += 1,
        }
    }
    true
}

/// The exact value of a decimal number: its sign, its digits with no zero at either end, and the power of ten of the
/// last. Zero is one value with either sign.
fn decimal(text: &str) -> Option<(bool, String, i64)> {
    let (negative, text) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text),
    };
    let (mantissa, exponent) = text.split_once(['e', 'E']).unwrap_or((text, "0"));
    let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let digits = format!("{whole}{fraction}");
    if digits.is_empty() || !digits.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let digits = digits.trim_start_matches('0');
    if digits.is_empty() {
        return Some((false, String::new(), 0));
    }
    let kept = digits.trim_end_matches('0');
    let dropped = i64::try_from(digits.len() - kept.len()).ok()?;
    let shift = dropped.checked_sub(i64::try_from(fraction.len()).ok()?)?;
    let exponent = exponent.parse::<i64>().ok()?.checked_add(shift)?;
    Some((negative, kept.to_string(), exponent))
}

/// `host`'s `ToolResult`: what a tool answered. All of it is outside text.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ToolResult {
    pub texts: Vec<String>,
    /// How many things the answer had that are not among `texts`.
    pub left: u32,
}

impl ToolResult {
    /// The first `MOST_TEXTS` of `texts`; the rest are counted in `left`, beside what the place already left out.
    pub fn new(mut texts: Vec<String>, left: u32) -> ToolResult {
        let past = texts.len().saturating_sub(MOST_TEXTS);
        texts.truncate(MOST_TEXTS);
        ToolResult {
            texts,
            left: left.saturating_add(u32::try_from(past).unwrap_or(u32::MAX)),
        }
    }

    /// As the log writes the record.
    pub fn to_json(&self) -> Value {
        let texts = self.texts.iter().map(|t| Value::string(t.clone()));
        let left = i32::try_from(self.left).unwrap_or(i32::MAX);
        Value::object([
            ("texts", Value::Array(texts.collect())),
            ("left", Value::Number(f64::from(left))),
        ])
    }

    /// The record `j`, as `to_json` writes it; `left` may be left out.
    pub fn from_json(j: &Value) -> Option<ToolResult> {
        let texts = j.get("texts")?.as_array()?;
        let texts = texts
            .iter()
            .map(|t| t.as_str().map(str::to_string))
            .collect::<Option<_>>()?;
        let left = j.get("left").and_then(Value::as_f64).unwrap_or(0.0);
        Some(ToolResult::new(texts, left as u32))
    }
}

/// A tool a Program may call: what a person reads before running it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ToolScope {
    pub server: String,
    pub name: String,
    pub effect: ToolEffect,
    pub limit: Limit,
}

impl std::fmt::Display for ToolScope {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let server = crate::shown::line(&self.server);
        write!(f, "{server}/{} that {}", self.name, self.effect.word())?;
        if !self.limit.is_none() {
            write!(f, ", {}", self.limit)?;
        }
        Ok(())
    }
}

/// The tools among `destinations`, sorted, each once. One `tool_problem` refuses is left out: its values are not to be
/// repeated, nor declared to a place.
pub fn tool_scopes(destinations: &[Value]) -> Vec<ToolScope> {
    let mut out: Vec<ToolScope> = destinations
        .iter()
        .filter(|d| Destination::of(d) == Some(Destination::Tool) && tool_problem(d).is_none())
        .map(|d| ToolScope {
            server: text_of(d, "server").to_string(),
            name: text_of(d, "name").to_string(),
            effect: ToolEffect::of(d),
            limit: Limit::of(d),
        })
        .collect();
    out.sort();
    out.dedup();
    out
}
