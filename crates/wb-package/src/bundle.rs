//! The bundle: a package as one JSON file, `{ "format": "wb-bundle", "files": { path: text | { "base64": bytes } } }`,
//! the same files map as a folder of files. A file that is valid UTF-8 is its text; any other is
//! `{ "base64": "<bytes>" }`, so a bundle with no binary file is plain text throughout.

use crate::check::Files;
use crate::codes::{PackageDiagnostic, diag};
use crate::paths::{file_and_folder, is_package_path};
use wb_base::base64;
use wb_base::{Value, parse};

pub const BUNDLE_FORMAT: &str = "wb-bundle";

fn bad(why: &str) -> Vec<PackageDiagnostic> {
    vec![diag(
        "K010",
        format!("the bundle is not a package bundle: {why}"),
        format!(
            "write it as {{ \"format\": \"{BUNDLE_FORMAT}\", \"files\": {{ \"<path>\": \"<text>\" or {{ \"base64\": \"<bytes>\" }} }} }}"
        ),
        None,
    )]
}

/// Reads a bundle's text into the files map. A path is checked as a package path; a dotfile is kept (the
/// checker drops it, as it does an upload's).
pub fn read_bundle(text: &str) -> Result<Files, Vec<PackageDiagnostic>> {
    let value = parse(text).map_err(|e| bad(&format!("not JSON ({})", e.message)))?;
    let Value::Object(top) = &value else {
        return Err(bad("not a JSON object"));
    };
    if top.get("format").and_then(Value::as_str) != Some(BUNDLE_FORMAT) {
        return Err(bad(&format!("\"format\" is not \"{BUNDLE_FORMAT}\"")));
    }
    let extra: Vec<String> = top
        .keys()
        .filter(|k| *k != "format" && *k != "files")
        .map(|k| format!("\"{k}\""))
        .collect();
    if !extra.is_empty() {
        return Err(bad(&format!("unknown key {}", extra.join(", "))));
    }
    let Some(Value::Object(listed)) = top.get("files") else {
        return Err(bad("\"files\" is not an object of path to text"));
    };
    let mut files = Files::new();
    for (path, content) in listed.iter() {
        if !is_package_path(path) {
            return Err(bad(&format!(
                "\"{path}\" is not a normalized relative path (no format control either)"
            )));
        }
        let bytes = match content {
            Value::String(s) => Some(s.as_bytes().to_vec()),
            Value::Object(o) if o.len() == 1 => o.get("base64").and_then(Value::as_str).and_then(base64::decode),
            _ => None,
        };
        let Some(bytes) = bytes else {
            return Err(bad(&format!(
                "\"{path}\" is neither text nor {{ \"base64\": \"<bytes>\" }}"
            )));
        };
        files.insert(path.clone(), bytes);
    }
    if let Some((file, inside)) = file_and_folder(files.keys().map(String::as_str)) {
        return Err(bad(&format!(
            "\"{file}\" is a file and \"{inside}\" is inside it: no folder can hold both"
        )));
    }
    Ok(files)
}

fn string(s: &str, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{8}' => out.push_str("\\b"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\u{c}' => out.push_str("\\f"),
            '\r' => out.push_str("\\r"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

/// The bundle text of a files map, indented by two spaces as `JSON.stringify(_, null, 2)` writes it, paths
/// sorted (by UTF-16 code unit) so one package makes one file.
pub fn write_bundle(files: &Files) -> String {
    let mut entries: Vec<(&String, &Vec<u8>)> = files.iter().collect();
    entries.sort_by(|a, b| a.0.encode_utf16().cmp(b.0.encode_utf16()));
    let mut out = format!("{{\n  \"format\": \"{BUNDLE_FORMAT}\",\n  \"files\": {{");
    for (i, (path, bytes)) in entries.iter().enumerate() {
        out.push_str(if i == 0 { "\n    " } else { ",\n    " });
        string(path, &mut out);
        out.push_str(": ");
        match std::str::from_utf8(bytes) {
            Ok(text) => string(text, &mut out),
            Err(_) => {
                out.push_str("{\n      \"base64\": ");
                string(&base64::encode(bytes), &mut out);
                out.push_str("\n    }");
            }
        }
    }
    out.push_str(if entries.is_empty() { "}\n}\n" } else { "\n  }\n}\n" });
    out
}
