//! `x-mcp-header`: the arguments a tool's schema marks to be headers too, which only HTTP sends.

use super::modern::encoded;
use std::collections::BTreeSet;
use wb_base::{Value, number_text};

/// The largest integer a header may carry.
const SAFE: f64 = 9_007_199_254_740_991.0;

#[derive(Clone, Debug)]
pub(crate) struct Mark {
    /// The `properties` keys that lead to the argument.
    path: Vec<String>,
    header: String,
}

fn is_token(name: &str) -> bool {
    let tchar = |b: u8| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b);
    !name.is_empty() && name.bytes().all(tchar)
}

fn is_primitive(schema: &Value) -> bool {
    let primitive = |t: &Value| matches!(t.as_str(), Some("string" | "integer" | "boolean"));
    match schema.get("type") {
        Some(Value::Array(types)) => {
            types.iter().any(primitive) && types.iter().all(|t| primitive(t) || t.as_str() == Some("null"))
        }
        Some(one) => primitive(one),
        None => false,
    }
}

/// Walks `schema`, where `path` is `Some` while only `properties` keys have led here. `false`: a mark is wrong.
fn walk(schema: &Value, path: Option<&[String]>, seen: &mut BTreeSet<String>, out: &mut Vec<Mark>) -> bool {
    match schema {
        Value::Array(items) => items.iter().all(|s| walk(s, None, seen, out)),
        Value::Object(entries) => {
            if let Some(mark) = schema.get("x-mcp-header") {
                let (Some(path), Some(name)) = (path.filter(|p| !p.is_empty()), mark.as_str()) else {
                    return false;
                };
                if !is_token(name) || !is_primitive(schema) || !seen.insert(name.to_ascii_lowercase()) {
                    return false;
                }
                out.push(Mark {
                    path: path.to_vec(),
                    header: name.to_string(),
                });
            }
            entries.iter().all(|(key, under)| match (key.as_str(), under) {
                // the keys of `properties` are names of arguments, not of the schema's words
                ("properties", Value::Object(properties)) => properties.iter().all(|(name, s)| {
                    let below = path.map(|p| {
                        let mut below = p.to_vec();
                        below.push(name.clone());
                        below
                    });
                    walk(s, below.as_deref(), seen, out)
                }),
                // data, not schema
                ("default" | "examples" | "enum" | "const", _) => true,
                _ => walk(under, None, seen, out),
            })
        }
        _ => true,
    }
}

/// The marks of a tool's `inputSchema`; `None` where one is wrong, and the tool is not to be listed.
pub(crate) fn marks(schema: Option<&Value>) -> Option<Vec<Mark>> {
    let mut out = Vec::new();
    let Some(schema) = schema else { return Some(out) };
    walk(schema, Some(&[]), &mut BTreeSet::new(), &mut out).then_some(out)
}

/// The `Mcp-Param-…` headers of `arguments`; `None` where a marked argument cannot be a header.
pub(crate) fn headers(marks: &[Mark], arguments: &Value) -> Option<Vec<(String, String)>> {
    let mut out = Vec::new();
    for mark in marks {
        let value = mark.path.iter().try_fold(arguments, |v, key| v.get(key));
        let text = match value {
            None | Some(Value::Null) => continue,
            Some(Value::String(s)) => s.clone(),
            Some(Value::Bool(b)) => b.to_string(),
            Some(Value::Number(n)) if n.fract() == 0.0 && n.abs() <= SAFE => number_text(*n),
            Some(_) => return None,
        };
        out.push((format!("Mcp-Param-{}", mark.header), encoded(&text)));
    }
    Some(out)
}
