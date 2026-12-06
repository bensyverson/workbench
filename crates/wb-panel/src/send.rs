//! The shapes of `send`. Only shapes are checked here: whether a part or a tool declares the name, and which view may
//! send which, is a load check's to say.

use crate::values::{is_data, is_record};
use wb_base::{OrderedMap, Value};

const KINDS: [&str; 3] = ["control", "param", "edit"];

pub const SEND_FIX: &str = "use { control: \"<input>\", value: <record> }, { param: \"<param>\", value: <value> } or { edit: \"arg.<address>\", value: <value> }; a tool's view uses { act: \"<action>\", with: <data> }";
pub const SLIDER_FIX: &str = "a slider adds the number itself: use { param: \"<param>\" }, { edit: \"arg.<address>\" } or { control: \"<input>\", field: \"<field>\", value: { <the other fields> } }";

fn target_ok(name: &str) -> bool {
    ["arg.", "param."]
        .iter()
        .any(|p| name.len() > p.len() && name.starts_with(p))
}

/// The one of control, param or edit a record names, or what is wrong.
fn kind_of(record: &OrderedMap<String, Value>) -> Result<&'static str, String> {
    if record.contains_key("act") {
        return Err("a slider cannot act: an act is a tool's send, of a press".into());
    }
    let kinds: Vec<&&str> = KINDS.iter().filter(|k| record.contains_key(**k)).collect();
    let [kind] = kinds[..] else {
        return Err("send names exactly one of control, param or edit".into());
    };
    match record.get(*kind) {
        Some(Value::String(name)) if !name.is_empty() && (*kind != "edit" || target_ok(name)) => Ok(kind),
        _ => Err(format!("send has a wrong {kind}")),
    }
}

/// What is wrong with a tool's send, or none.
fn act_fault(send: &OrderedMap<String, Value>) -> Option<String> {
    if let Some(extra) = send.keys().find(|k| *k != "act" && *k != "with") {
        return Some(format!("send has an unknown key \"{extra}\""));
    }
    match send.get("act") {
        Some(Value::String(s)) if !s.is_empty() => {}
        _ => return Some("send has a wrong act".into()),
    }
    match send.get("with") {
        Some(w) if is_record(w) && is_data(w, 0) => None,
        _ => Some("a tool's act takes with: its data, a plain object".into()),
    }
}

/// What is wrong with the send of a press, or none.
pub fn send_fault(send: &Value) -> Option<String> {
    let Value::Object(record) = send else {
        return Some("send is data, a plain object".into());
    };
    if record.contains_key("act") {
        return act_fault(record);
    }
    let kind = match kind_of(record) {
        Ok(kind) => kind,
        Err(fault) => return Some(fault),
    };
    if let Some(extra) = record.keys().find(|k| *k != kind && *k != "value") {
        return Some(format!("send has an unknown key \"{extra}\""));
    }
    let Some(value) = record.get("value") else {
        return Some(format!("send with {kind} needs value"));
    };
    if !is_data(value, 0) {
        return Some("send value is data: strings, numbers, booleans, null, and lists and objects of them".into());
    }
    (kind == "control" && !is_record(value)).then(|| "send to a control has a record as its value".into())
}

/// What is wrong with a slider's send, which leaves the value out, or none.
pub fn slider_send_fault(send: &Value) -> Option<String> {
    let Value::Object(record) = send else {
        return Some("send is data, a plain object".into());
    };
    let kind = match kind_of(record) {
        Ok(kind) => kind,
        Err(fault) => return Some(fault),
    };
    let allowed: &[&str] = if kind == "control" {
        &["control", "field", "value"]
    } else {
        &[kind]
    };
    if let Some(extra) = record.keys().find(|k| !allowed.contains(&k.as_str())) {
        return Some(format!("a slider's send with {kind} has no \"{extra}\""));
    }
    if kind != "control" {
        return None;
    }
    let field = match record.get("field") {
        None => "value",
        Some(Value::String(s)) => s,
        Some(_) => return Some("a slider's send has a wrong field or value".into()),
    };
    let empty = Value::Object(OrderedMap::new());
    let value = record.get("value").unwrap_or(&empty);
    match value {
        Value::Object(fields) if is_data(value, 0) => fields
            .contains_key(field)
            .then(|| format!("value holds \"{field}\", the field the slider sets")),
        _ => Some("a slider's send has a wrong field or value".into()),
    }
}
