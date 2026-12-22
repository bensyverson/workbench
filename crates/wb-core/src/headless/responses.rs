//! The answers a headless run's fetches, asks and tool calls get (bench/HOST.md `[host.responses]`): the rows of a response file,
//! or the outcomes an earlier record holds. A request takes the first unused row of its kind that matches it.

use super::ask::Canned;
use crate::session_run::writes;
use wb_base::OrderedMap;
use wb_base::{Value, canonical, parse};
use wb_host::Destination;
use wb_host::ask::{self, AnsweredBy, Fallback, Tier};
use wb_host::tool::ToolResult;
use wb_run::{Refusal, RunRecord, WorkbenchRecord};

/// What one row answers.
#[derive(Clone, Debug)]
pub(crate) enum Answer {
    Done {
        status: u16,
        headers: Vec<(String, String)>,
        body: Vec<u8>,
    },
    /// An ask row's `done`: what the model said, before the request is read.
    Reply(Canned),
    /// The answer a record holds, as it was.
    Answered(ask::Answer),
    /// A tool call's `done`, from a row or a record.
    Invoked(ToolResult),
    Refused(Refusal),
    Failed(String),
}

/// What a row asks of a request.
#[derive(Clone, Debug)]
enum Match {
    /// A fetch row: the fields it names; one left out matches any value.
    Fields(Vec<(Field, String)>),
    /// An ask row, each part matching any value when left out.
    Ask {
        tier: Option<Tier>,
        /// Words in `system` or in a message.
        contains: Option<String>,
        tag: Option<String>,
    },
    /// An invoke row, each part matching any value when left out.
    Invoke {
        server: Option<String>,
        tool: Option<String>,
        /// Words in `input`.
        contains: Option<String>,
        tag: Option<String>,
    },
    /// The request a record's outcome carries, whole.
    Equal(Value),
}

#[derive(Clone, Copy, Debug)]
enum Field {
    To,
    Method,
    Path,
    Tag,
}

impl Field {
    const ALL: [Field; 4] = [Field::To, Field::Method, Field::Path, Field::Tag];

    fn key(self) -> &'static str {
        match self {
            Field::To => "to",
            Field::Method => "method",
            Field::Path => "path",
            Field::Tag => "tag",
        }
    }

    /// The field's value in a request as the log writes it.
    fn of(self, request: &Value) -> Option<&str> {
        match self {
            Field::To => request.get("to")?.get("origin")?.as_str(),
            _ => request.get(self.key())?.as_str(),
        }
    }
}

#[derive(Clone, Debug)]
struct Row {
    matches: Match,
    answer: Answer,
    used: bool,
}

/// A response file, read whole before the run takes a command.
#[derive(Clone, Debug, Default)]
pub(crate) struct Responses {
    rows: Vec<Row>,
}

impl Responses {
    /// Reads `text`: a JSON array of rows, or a run record. `body` reads a row's body file by the name it gives.
    pub(crate) fn read(text: &str, body: &dyn Fn(&str) -> Option<Vec<u8>>) -> Result<Responses, String> {
        let j = parse(text).map_err(|_| "it is not JSON".to_string())?;
        let rows = match j.as_array() {
            Some(rows) => rows
                .iter()
                .zip(row_texts(text))
                .enumerate()
                .map(|(i, (r, text))| {
                    row(r, body)
                        .and_then(|row| as_written(row, text))
                        .map_err(|e| format!("row {}: {e}", i + 1))
                })
                .collect::<Result<_, _>>()?,
            None => recorded(&j)?,
        };
        Ok(Responses { rows })
    }

    /// The answer to `request`, a `Fetch`, an `Ask` or an `Invoke` (`kind`) as the log writes it, from the first unused row that
    /// matches.
    pub(crate) fn answer(&mut self, kind: &str, request: &Value) -> Option<Answer> {
        let row = self.rows.iter_mut().find(|r| {
            !r.used
                && match &r.matches {
                    Match::Fields(fields) => {
                        kind == "Fetch" && fields.iter().all(|(f, want)| f.of(request) == Some(want.as_str()))
                    }
                    Match::Ask { tier, contains, tag } => {
                        kind == "Ask" && ask_matches(request, *tier, contains.as_deref(), tag.as_deref())
                    }
                    Match::Invoke {
                        server,
                        tool,
                        contains,
                        tag,
                    } => {
                        kind == "Invoke" && {
                            let to = request.get("to").unwrap_or(&Value::Null);
                            let is = |v: &Value, key: &str, want: &Option<String>| {
                                want.as_deref()
                                    .is_none_or(|w| v.get(key).and_then(Value::as_str) == Some(w))
                            };
                            let input = request.get("input").and_then(Value::as_str).unwrap_or("");
                            is(to, "server", server)
                                && is(to, "name", tool)
                                && is(request, "tag", tag)
                                && contains.as_deref().is_none_or(|words| input.contains(words))
                        }
                    }
                    Match::Equal(recorded) => same(recorded, request),
                }
        })?;
        row.used = true;
        Some(row.answer.clone())
    }

    /// A limit refused `request` before any row was asked: the first unused row of a record that holds that outcome
    /// for it is used up, as the request the record was made of used it.
    pub(crate) fn use_up_limited(&mut self, request: &Value) {
        let row = self.rows.iter_mut().find(|r| {
            !r.used
                && matches!(r.answer, Answer::Refused(Refusal::Limited))
                && matches!(&r.matches, Match::Equal(recorded) if same(recorded, request))
        });
        if let Some(row) = row {
            row.used = true;
        }
    }
}

/// Whether a record's request and this one are one: a default may be left out, and a limit is no part of either, so a
/// record serves the Program after its limits change.
fn same(recorded: &Value, request: &Value) -> bool {
    writes::key(&with_defaults(recorded)) == writes::key(&with_defaults(request))
}

/// Which request `request` is, by where it goes. An `Ask`'s `Model` may leave out every field, so its messages say.
fn kind_of(request: &Value) -> Option<Destination> {
    if request.get("messages").is_some() {
        return Some(Destination::Model);
    }
    request.get("to").and_then(Destination::of)
}

/// `request` with each default field that it and its destination leave out: a record may leave one out, as it replays
/// without it.
fn with_defaults(request: &Value) -> Value {
    let mut full = request.clone();
    let Value::Object(fields) = &mut full else {
        return full;
    };
    let empty = || Value::Array(Vec::new());
    let text = |t: &str| Value::string(t);
    let (defaults, to) = match kind_of(request) {
        Some(Destination::Model) => (
            vec![("system", text("")), ("format", text("text")), ("tag", text(""))],
            vec![
                ("tier", text("balanced")),
                ("search", Value::Bool(false)),
                ("prefer", Value::Null),
                ("fallback", text(Fallback::Tier.word())),
            ],
        ),
        Some(Destination::Tool) => (
            vec![("input", text("{}")), ("tag", text(""))],
            vec![("effect", text("writes"))],
        ),
        Some(Destination::Endpoint) | None => (
            vec![
                ("method", text("get")),
                ("query", empty()),
                ("headers", empty()),
                ("body", text(&bench_rt::blob::put(Vec::new()).0)),
                ("want", empty()),
                ("tag", text("")),
            ],
            vec![("auth", text("none"))],
        ),
    };
    let fill = |fields: &mut wb_base::Value, defaults: Vec<(&str, Value)>| {
        if let Value::Object(fields) = fields {
            for (key, value) in defaults {
                if fields.get(key).is_none() {
                    fields.insert(key.to_string(), value);
                }
            }
        }
    };
    if let Some(mut inner) = fields.get("to").cloned() {
        fill(&mut inner, to);
        fields.insert("to".to_string(), inner);
    }
    fill(&mut full, defaults);
    full
}

fn ask_matches(request: &Value, tier: Option<Tier>, contains: Option<&str>, tag: Option<&str>) -> bool {
    let text = |v: &Value, key: &str| v.get(key).and_then(Value::as_str).unwrap_or("").to_string();
    let asked = request.get("to").map(|to| text(to, "tier"));
    let messages = request.get("messages").and_then(Value::as_array).unwrap_or_default();
    tier.is_none_or(|t| asked.as_deref() == Some(t.word()))
        && tag.is_none_or(|t| text(request, "tag") == t)
        && contains.is_none_or(|words| {
            text(request, "system").contains(words) || messages.iter().any(|m| text(m, "text").contains(words))
        })
}

/// The text of each element of `array`, which reads as a JSON array.
fn row_texts(array: &str) -> Vec<&str> {
    let (mut out, mut depth, mut from, mut in_string, mut escaped) = (Vec::new(), 0_usize, 0, false, false);
    for (at, c) in array.char_indices() {
        if in_string {
            in_string = escaped || c != '"';
            escaped = !escaped && c == '\\';
            continue;
        }
        match c {
            '"' => in_string = true,
            '[' | '{' => {
                depth += 1;
                if depth == 1 {
                    from = at + 1;
                }
            }
            ',' if depth == 1 => {
                out.push(&array[from..at]);
                from = at + 1;
            }
            ']' | '}' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    out.push(&array[from..at]);
                }
            }
            _ => {}
        }
    }
    out
}

/// A tool's result is written again from the numbers read, so one that would not come back as written is refused. The
/// only numbers of an invoke's row are in its result.
fn as_written(row: Row, text: &str) -> Result<Row, String> {
    if matches!(row.answer, Answer::Invoked(_)) && !wb_host::tool::numbers_come_back(text) {
        return Err("a number in the result would be rounded: give it as a string".to_string());
    }
    Ok(row)
}

/// The keys every row may have; each outcome adds its own.
const KEYS: [&str; 2] = ["request", "outcome"];

fn row(r: &Value, body: &dyn Fn(&str) -> Option<Vec<u8>>) -> Result<Row, String> {
    let Value::Object(o) = r else {
        return Err("a row is an object".to_string());
    };
    let text = |key: &str| match o.get(key) {
        None => Ok(None),
        Some(Value::String(s)) => Ok(Some(s.as_str())),
        Some(_) => Err(format!("`{key}` is a string")),
    };
    let kind = match text("request")? {
        Some("fetch") => Destination::Endpoint,
        Some("ask") => Destination::Model,
        Some("invoke") => Destination::Tool,
        _ => return Err("`request` is \"fetch\", \"ask\" or \"invoke\"".to_string()),
    };
    let outcome = text("outcome")?.unwrap_or_default();
    let own: &[&str] = match outcome {
        "done" => match kind {
            Destination::Model => &["text", "truncated", "by", "model"],
            Destination::Endpoint => &["status", "headers", "body"],
            Destination::Tool => &["result", "results", "body"],
        },
        "refused" | "failed" => &["why"],
        _ => return Err("`outcome` is \"done\", \"refused\" or \"failed\"".to_string()),
    };
    let matched: Vec<&str> = match kind {
        Destination::Model => vec!["tier", "contains", "tag"],
        Destination::Endpoint => Field::ALL.iter().map(|f| f.key()).collect(),
        Destination::Tool => vec!["server", "tool", "contains", "tag"],
    };
    if let Some((key, _)) = o.iter().find(|(k, _)| {
        [&KEYS[..], own, &matched]
            .iter()
            .all(|keys| !keys.contains(&k.as_str()))
    }) {
        let of = match kind {
            Destination::Model => "n ask's",
            Destination::Endpoint => "",
            Destination::Tool => "n invoke's",
        };
        return Err(format!("a{of} `{outcome}` row has no `{key}`"));
    }
    let owned = |key: &str| text(key).map(|t| t.map(str::to_string));
    let matches = match kind {
        Destination::Model => {
            let tier = text("tier")?
                .map(|w| Tier::parse(w).ok_or("`tier` is \"fast\", \"balanced\" or \"best\""))
                .transpose()?;
            Match::Ask {
                tier,
                contains: owned("contains")?,
                tag: owned("tag")?,
            }
        }
        Destination::Endpoint => {
            let mut fields = Vec::new();
            for f in Field::ALL {
                if let Some(want) = text(f.key())? {
                    fields.push((f, want.to_string()));
                }
            }
            Match::Fields(fields)
        }
        Destination::Tool => Match::Invoke {
            server: owned("server")?,
            tool: owned("tool")?,
            contains: owned("contains")?,
            tag: owned("tag")?,
        },
    };
    let why = || text("why")?.ok_or_else(|| format!("a `{outcome}` row needs `why`"));
    let answer = match outcome {
        "refused" => Answer::Refused(
            Refusal::parse(why()?)
                .ok_or("`why` of a refusal is \"notOffered\", \"declined\", \"tooLarge\" or \"limited\"")?,
        ),
        "failed" => Answer::Failed(why()?.to_string()),
        _ if kind == Destination::Tool => Answer::Invoked(tool_result(o, body)?),
        _ if kind == Destination::Model => {
            let truncated = match o.get("truncated") {
                None => false,
                Some(Value::Bool(b)) => *b,
                Some(_) => return Err("`truncated` is true or false".to_string()),
            };
            let by = text("by")?
                .map(|w| AnsweredBy::parse(w).ok_or("`by` is \"tier\" or \"preferred\""))
                .transpose()?;
            let model = text("model")?.map(str::to_string);
            let text = text("text")?.ok_or("an ask's `done` row needs `text`")?.to_string();
            Answer::Reply(Canned {
                text,
                truncated,
                by,
                model,
            })
        }
        _ => {
            let status = o
                .get("status")
                .and_then(Value::as_f64)
                .and_then(status_of)
                .ok_or("a `done` row needs `status`, a number from 100 to 599")?;
            let headers = match o.get("headers") {
                None => Vec::new(),
                Some(Value::Object(h)) => h
                    .iter()
                    .map(|(n, v)| Some((n.clone(), v.as_str()?.to_string())))
                    .collect::<Option<_>>()
                    .ok_or("each of `headers` is a string")?,
                Some(_) => return Err("`headers` is an object of strings".to_string()),
            };
            let body = match text("body")? {
                None => Vec::new(),
                Some(name) => body(name).ok_or_else(|| format!("the body file `{name}` cannot be read"))?,
            };
            Answer::Done { status, headers, body }
        }
    };
    Ok(Row {
        matches,
        answer,
        used: false,
    })
}

/// What an invoke row's `done` gives: one of `result` (one JSON value, one text), `results` (a text each) or `body` (a
/// file's text).
fn tool_result(o: &OrderedMap<String, Value>, body: &dyn Fn(&str) -> Option<Vec<u8>>) -> Result<ToolResult, String> {
    let text = |v: &Value| match v {
        Value::String(s) => s.clone(),
        other => canonical(other),
    };
    let texts = match (o.get("result"), o.get("results"), o.get("body")) {
        (Some(one), None, None) => vec![text(one)],
        (None, Some(Value::Array(each)), None) => each.iter().map(text).collect(),
        (None, Some(_), None) => return Err("`results` is an array".to_string()),
        (None, None, Some(Value::String(name))) => {
            let bytes = body(name).ok_or_else(|| format!("the body file `{name}` cannot be read"))?;
            vec![String::from_utf8(bytes).map_err(|_| format!("the body file `{name}` is not UTF-8 text"))?]
        }
        _ => {
            return Err(
                "an invoke's `done` row needs one of `result`, `results` or `body` (a file's name)".to_string(),
            );
        }
    };
    Ok(ToolResult::new(texts, 0))
}

/// A status a response can have.
pub(crate) fn status_of(n: f64) -> Option<u16> {
    (n.fract() == 0.0 && (100.0..=599.0).contains(&n)).then_some(n as u16)
}

/// A row for each fetch, ask and tool call outcome a record holds, in the order logged: a Program's record or a workbench's.
fn recorded(j: &Value) -> Result<Vec<Row>, String> {
    let inputs = match (RunRecord::from_json(j), WorkbenchRecord::from_json(j)) {
        (Ok(r), _) => r.log.inputs,
        (_, Ok(r)) => r.inputs,
        (Err(why), _) => return Err(format!("it is neither an array of rows nor a run record ({why})")),
    };
    Ok(inputs.iter().filter_map(|i| recorded_row(&i.json_value())).collect())
}

fn recorded_row(value: &Value) -> Option<Row> {
    let (case, body) = ["done", "refused", "failed"]
        .iter()
        .find_map(|case| Some((*case, value.get(case)?)))?;
    let request = body.get("request")?;
    // another effect's outcome has no `to`, and is no row
    request.get("to")?;
    let kind = kind_of(request)?;
    if kind == Destination::Endpoint {
        request.get("path")?;
    }
    let why = || body.get("why").and_then(Value::as_str);
    let answer = match case {
        "refused" => Answer::Refused(Refusal::parse(why()?)?),
        "failed" => Answer::Failed(why()?.to_string()),
        _ if kind == Destination::Model => Answer::Answered(ask::Answer::from_json(body.get("answer")?)?),
        _ if kind == Destination::Tool => Answer::Invoked(ToolResult::from_json(body.get("result")?)?),
        _ => {
            let response = body.get("response")?;
            let text = |v: &Value, key: &str| v.get(key).and_then(Value::as_str).map(str::to_string);
            let headers = response.get("headers")?.as_array()?;
            // the record's blobs are held once it is read
            let hash = response.get("body")?.get("hash")?.as_str()?;
            Answer::Done {
                status: response.get("status")?.as_f64().and_then(status_of)?,
                headers: headers
                    .iter()
                    .filter_map(|h| Some((text(h, "name")?, text(h, "value")?)))
                    .collect(),
                body: bench_rt::blob::get(hash)?.to_vec(),
            }
        }
    };
    Some(Row {
        matches: Match::Equal(request.clone()),
        answer,
        used: false,
    })
}

#[cfg(test)]
mod long_number_tests {
    use super::*;

    fn read(row: &str) -> Result<Responses, String> {
        Responses::read(
            &format!("[{{\"request\":\"fetch\",\"outcome\":\"refused\",\"why\":\"declined\"}}, {row}]"),
            &|_| None,
        )
    }

    #[test]
    fn a_result_with_a_number_that_would_be_rounded_is_refused() {
        let row = |of: &str| format!("{{\"request\":\"invoke\",\"tool\":\"a]}}\\\"\",\"outcome\":\"done\",{of}}}");
        for of in [
            r#""result":{"id":12345678901234567890}"#,
            r#""results":["a",12345678901234567890]"#,
        ] {
            let Err(why) = read(&row(of)) else {
                panic!("read: {of}");
            };
            assert!(why.starts_with("row 2: ") && why.contains("as a string"), "{why}");
        }
        for of in [
            r#""result":{"id":"12345678901234567890","n":1.50}"#,
            r#""results":["[,{",2]"#,
        ] {
            assert!(read(&row(of)).is_ok(), "{of}");
        }
    }
}
