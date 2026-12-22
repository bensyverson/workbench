//! JSON-RPC 2.0, as far as MCP uses it.

use wb_base::{Value, canonical};

/// A message as a server says it.
#[derive(Debug)]
pub(crate) enum Incoming {
    Reply {
        /// As it was written, so that a text is no number.
        id: Value,
        answer: Answer,
    },
    Request {
        id: Value,
        method: String,
    },
    Notification,
}

#[derive(Debug)]
pub(crate) enum Answer {
    Result(Value),
    Error {
        code: Option<i64>,
        data: Option<Value>,
    },
    /// Neither: the reply does not read.
    Neither,
}

pub(crate) fn id_value(id: u64) -> Value {
    Value::Number(id as f64)
}

fn message<const N: usize>(entries: [(&str, Value); N]) -> Value {
    let version = ("jsonrpc", Value::string("2.0"));
    Value::object(std::iter::once(version).chain(entries))
}

/// A message's one line.
pub(crate) fn request(id: u64, method: &str, params: Value) -> String {
    canonical(&message([
        ("id", id_value(id)),
        ("method", Value::string(method)),
        ("params", params),
    ]))
}

pub(crate) fn notification(method: &str, params: Option<Value>) -> String {
    let method = ("method", Value::string(method));
    canonical(&match params {
        Some(params) => message([method, ("params", params)]),
        None => message([method]),
    })
}

/// The reply to a server's request: a `ping` is answered, and nothing else is offered.
pub(crate) fn to_their_request(id: Value, method: &str) -> String {
    let said = if method == "ping" {
        ("result", Value::object::<&str>([]))
    } else {
        let code = ("code", Value::Number(-32601.0));
        let error = Value::object([code, ("message", Value::string("Method not found"))]);
        ("error", error)
    };
    canonical(&message([("id", id), said]))
}

pub(crate) fn error_of(error: &Value) -> Answer {
    let code = error.get("code").and_then(Value::as_f64);
    Answer::Error {
        code: code.filter(|c| c.fract() == 0.0).map(|c| c as i64),
        data: error.get("data").cloned(),
    }
}

/// `None`: no JSON-RPC message.
pub(crate) fn read(message: &Value) -> Option<Incoming> {
    if message.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
        return None;
    }
    let id = message.get("id").filter(|id| **id != Value::Null).cloned();
    if let Some(method) = message.get("method") {
        let method = method.as_str()?.to_string();
        return Some(match id {
            Some(id) => Incoming::Request { id, method },
            None => Incoming::Notification,
        });
    }
    let answer = match (message.get("result"), message.get("error")) {
        (Some(result), None) => Answer::Result(result.clone()),
        (None, Some(error)) => error_of(error),
        _ => Answer::Neither,
    };
    Some(Incoming::Reply { id: id?, answer })
}
