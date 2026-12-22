//! The answers a headless run's fetches get (bench/HOST.md `[host.responses]`): the rows of a response file, or the
//! outcomes an earlier record holds. A request takes the first unused row that matches it.

use wb_base::{Value, canonical, parse};
use wb_run::{Refusal, RunRecord, WorkbenchRecord};

/// What one row answers.
#[derive(Clone, Debug)]
pub(crate) enum Answer {
    Done {
        status: u16,
        headers: Vec<(String, String)>,
        body: Vec<u8>,
    },
    Refused(Refusal),
    Failed(String),
}

/// What a row asks of a request.
#[derive(Clone, Debug)]
enum Match {
    /// The fields a row names; one left out matches any value.
    Fields(Vec<(Field, String)>),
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
                .enumerate()
                .map(|(i, r)| row(r, body).map_err(|e| format!("row {}: {e}", i + 1)))
                .collect::<Result<_, _>>()?,
            None => recorded(&j)?,
        };
        Ok(Responses { rows })
    }

    /// The answer to `request`, a `Fetch` as the log writes it, from the first unused row that matches.
    pub(crate) fn answer(&mut self, request: &Value) -> Option<Answer> {
        let row = self.rows.iter_mut().find(|r| {
            !r.used
                && match &r.matches {
                    Match::Fields(fields) => fields.iter().all(|(f, want)| f.of(request) == Some(want.as_str())),
                    Match::Equal(recorded) => canonical(recorded) == canonical(request),
                }
        })?;
        row.used = true;
        Some(row.answer.clone())
    }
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
    if text("request")? != Some("fetch") {
        return Err("`request` is \"fetch\"".to_string());
    }
    let outcome = text("outcome")?.unwrap_or_default();
    let own: &[&str] = match outcome {
        "done" => &["status", "headers", "body"],
        "refused" | "failed" => &["why"],
        _ => return Err("`outcome` is \"done\", \"refused\" or \"failed\"".to_string()),
    };
    if let Some((key, _)) = o.iter().find(|(k, _)| {
        !KEYS.contains(&k.as_str()) && !own.contains(&k.as_str()) && Field::ALL.iter().all(|f| f.key() != *k)
    }) {
        return Err(format!("a `{outcome}` row has no `{key}`"));
    }
    let mut fields = Vec::new();
    for f in Field::ALL {
        if let Some(want) = text(f.key())? {
            fields.push((f, want.to_string()));
        }
    }
    let why = || text("why")?.ok_or_else(|| format!("a `{outcome}` row needs `why`"));
    let answer = match outcome {
        "refused" => Answer::Refused(
            Refusal::parse(why()?).ok_or("`why` of a refusal is \"notOffered\", \"declined\" or \"tooLarge\"")?,
        ),
        "failed" => Answer::Failed(why()?.to_string()),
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
        matches: Match::Fields(fields),
        answer,
        used: false,
    })
}

/// A status a response can have.
pub(crate) fn status_of(n: f64) -> Option<u16> {
    (n.fract() == 0.0 && (100.0..=599.0).contains(&n)).then_some(n as u16)
}

/// A row for each fetch outcome a record holds, in the order logged: a Program's record or a workbench's.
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
    // a fetch's request alone has these: another effect's outcome is no row
    request.get("to")?.get("origin")?;
    request.get("path")?;
    let why = || body.get("why").and_then(Value::as_str);
    let answer = match case {
        "refused" => Answer::Refused(Refusal::parse(why()?)?),
        "failed" => Answer::Failed(why()?.to_string()),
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
