//! Requests and verdicts for the shared check files.

use wb_base::{Value, parse};

/// A JSON string literal of `s`.
pub fn q(s: &str) -> String {
    wb_base::canonical(&Value::string(s))
}

/// One request: `{"src": .., "entry": .., <extra>}` where `extra` is the JSON text of more members (or empty).
pub fn request(src: &str, entry: &str, extra: &str) -> Value {
    let more = if extra.is_empty() {
        String::new()
    } else {
        format!(", {extra}")
    };
    parse(&format!("{{\"src\": {}, \"entry\": {}{more}}}", q(src), q(entry))).expect("a request is JSON")
}

/// `case::case` on one request: the check's one-line verdict.
pub fn ask(src: &str, entry: &str, extra: &str) -> String {
    crate::case::case(&request(src, entry, extra))
}

pub fn root() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// A dogfood leg as a request: its Program file, the files beside it, `data/` and `packages/*`
/// (the node tests' `leg`).
pub fn leg(name: &str, entry: &str) -> Vec<(String, Value)> {
    let dir = root().join("scripts/bench-pkg-dogfood/legs").join(name);
    let texts = |d: &std::path::Path, ext: &str| -> Value {
        let mut names: Vec<_> = std::fs::read_dir(d)
            .map(|rd| {
                rd.filter_map(Result::ok)
                    .map(|e| e.file_name().to_string_lossy().into_owned())
                    .collect()
            })
            .unwrap_or_default();
        names.sort();
        Value::object(names.into_iter().filter(|f| f.ends_with(ext)).map(|f| {
            (
                f.clone(),
                Value::string(std::fs::read_to_string(d.join(&f)).expect("a leg file")),
            )
        }))
    };
    let mut packages = Vec::new();
    if let Ok(rd) = std::fs::read_dir(dir.join("packages")) {
        let mut names: Vec<_> = rd
            .filter_map(Result::ok)
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        for p in names {
            packages.push((p.clone(), texts(&dir.join("packages").join(&p), ".bench")));
        }
    }
    let mut data = Vec::new();
    if let Ok(rd) = std::fs::read_dir(dir.join("data")) {
        let mut names: Vec<_> = rd
            .filter_map(Result::ok)
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        for f in names {
            data.push((
                format!("data/{f}"),
                Value::string(std::fs::read_to_string(dir.join("data").join(&f)).expect("data")),
            ));
        }
    }
    vec![
        ("entry".to_string(), Value::string(entry)),
        ("files".to_string(), texts(&dir, ".bench")),
        ("data".to_string(), Value::object(data)),
        ("packages".to_string(), Value::object(packages)),
    ]
}

/// `entries` plus `more` as one request object.
pub fn with(mut entries: Vec<(String, Value)>, more: &str) -> Value {
    if let Value::Object(m) = parse(&format!("{{{more}}}")).expect("JSON members") {
        entries.extend(m.iter().map(|(k, v)| (k.clone(), v.clone())));
    }
    Value::object(entries)
}
