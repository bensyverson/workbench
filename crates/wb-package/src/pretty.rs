//! A manifest (and the notices report) as text: an object a key to a line, a list of plain values on one line, two
//! spaces of indent, a final newline.

use wb_base::json::{Value, canonical};

/// `v` laid out as the kit writes `wb-package.json`.
pub fn pretty(v: &Value) -> String {
    let mut out = String::new();
    write(v, 0, &mut out);
    out.push('\n');
    out
}

fn write(v: &Value, depth: usize, out: &mut String) {
    let pad = |n: usize| "  ".repeat(n);
    match v {
        Value::Object(m) if !m.is_empty() => {
            out.push_str("{\n");
            let last = m.len() - 1;
            for (i, (k, item)) in m.iter().enumerate() {
                out.push_str(&pad(depth + 1));
                out.push_str(&canonical(&Value::string(k.as_str())));
                out.push_str(": ");
                write(item, depth + 1, out);
                out.push_str(if i == last { "\n" } else { ",\n" });
            }
            out.push_str(&pad(depth));
            out.push('}');
        }
        Value::Array(items) if items.iter().any(|i| matches!(i, Value::Object(_) | Value::Array(_))) => {
            out.push_str("[\n");
            let last = items.len() - 1;
            for (i, item) in items.iter().enumerate() {
                out.push_str(&pad(depth + 1));
                write(item, depth + 1, out);
                out.push_str(if i == last { "\n" } else { ",\n" });
            }
            out.push_str(&pad(depth));
            out.push(']');
        }
        Value::Array(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                out.push_str(&canonical(item));
            }
            out.push(']');
        }
        other => out.push_str(&canonical(other)),
    }
}
